# Native IBT reader (`ibt_importer_raw`)

`crates/race-refinery-ingest/src/ibt_importer_raw.rs` reads iRacing IBT telemetry files using
only the Rust standard library. It does not use the `pitwall` crate and adds no dependency.

**Status:** the module is built and tested, but nothing calls it yet. `ibt_importer.rs`,
`frame_extractor.rs` and `traffic_sampler.rs` still read IBT files through `pitwall`.

## Why it exists

`pitwall` decodes a value only when the type asked for matches the type the file declares
exactly; otherwise it returns an error. `frame_extractor.rs` turns every such error into `0`
(`unwrap_or(0.0)`), so a channel read with the wrong width is silently zero on every frame.

This reader decodes each value by the type its header declares, then converts it to the number
the caller asks for:

- asking for `.f64()` on a `double` returns the full-precision value;
- asking for `.f64()` on a `float`, `int` or `bitField` widens it;
- asking for `.i32()` or `.bool()` on a `float` or `double` returns `None` instead of a truncated
  number.

## IBT file layout

All values are little-endian.

| Offset                | Block                                                  |
|-----------------------|--------------------------------------------------------|
| 0                     | `irsdk_header`, 112 bytes                              |
| 112                   | `irsdk_diskSubHeader`, 32 bytes                        |
| `var_header_offset`   | `num_vars` variable headers, 144 bytes each            |
| `session_info_offset` | session YAML, `session_info_len` bytes, Windows-1252   |
| `buf_offset`          | telemetry records, `buf_len` bytes each, one per tick  |

Variable types (`irsdk_VarType`):

| Raw | `VarType`  | Bytes |
|-----|------------|-------|
| 0   | `Char`     | 1     |
| 1   | `Bool`     | 1     |
| 2   | `Int`      | 4     |
| 3   | `BitField` | 4     |
| 4   | `Float`    | 4     |
| 5   | `Double`   | 8     |

A variable with any other type value is skipped, so a newer iRacing type does not stop an import.

## API

### Opening a file

```rust
use race_refinery_ingest::ibt_importer_raw::{RawIbt, Value, VarType};

let ibt = RawIbt::open(path)?;          // read the whole file and check it
let ibt = RawIbt::from_bytes(bytes)?;   // or check bytes already in memory
```

The whole file is loaded into memory, as `pitwall`'s `IbtReader` does. Errors are `IbtError`,
which implements `std::error::Error`, so `?` works inside functions returning `anyhow::Result`.

| `IbtError`  | Meaning                                                                         |
|-------------|---------------------------------------------------------------------------------|
| `Io`        | The file could not be read.                                                     |
| `Truncated` | The file ends before the header, variable table, session info or records it points to. |
| `Invalid`   | A header field holds an impossible value: a negative size, a zero tick rate, more than 4096 variables, or a variable that does not fit in a record. |

### Header

```rust
let h = ibt.header();
h.tick_rate;              // records per second, normally 60
h.session_start_date;     // Unix time the session started
h.session_lap_count;
h.session_record_count;   // 0 while the file is still being written
ibt.tick_rate();          // tick rate as f64
```

### Channels

```rust
let speed = ibt.var("Speed").context("no Speed channel")?;   // exact iRacing name
speed.var_type;    // VarType::Float
speed.unit;        // "m/s"
speed.desc;
speed.offset;      // byte offset inside each record
speed.count;       // more than 1 for per-car arrays

for v in ibt.vars() { /* every channel, in header order */ }
```

Look each channel up once, before the record loop, and keep the `&VarHeader`. That matches how
`FastFrameExtractor::from_schema` works today.

### Records

```rust
ibt.frame_count();         // whole records in the file
ibt.frame(0);              // Option<&[u8]>, one record
for frame in ibt.frames() { /* every record in order */ }
```

The record count is the header's `session_record_count`, capped at the number of whole records
actually in the file. When the header says 0 (a file still being written), it is counted from the
file length. A partly written last record is ignored.

### Reading values

| Call                       | Returns        | Notes                                                    |
|----------------------------|----------------|----------------------------------------------------------|
| `var.value(frame)`         | `Option<Value>` | Element 0 in its stored type.                            |
| `var.value_at(frame, i)`   | `Option<Value>` | Element `i` of an array; `None` past `count`.            |
| `var.f64(frame)`           | `Option<f64>`  | Any type; `bool` is 0 or 1.                              |
| `var.f32(frame)`           | `Option<f32>`  | Any type; a `double` loses precision.                    |
| `var.i32(frame)`           | `Option<i32>`  | `None` for `float` and `double`.                         |
| `var.bool(frame)`          | `Option<bool>` | `bool`, or a non-zero integer; `None` for `float` and `double`. |
| `value.as_bits()`          | `Option<u32>`  | Raw bits of a `bitField` (or `int`) for flag masks.      |

`None` from a read always means "not this type" or "out of range", never a stand-in zero.

### Session info

```rust
let yaml_1252: &[u8] = ibt.session_info_bytes();
```

The YAML comes back as stored, in Windows-1252, without trailing NULs. Decode it with the
importer's existing Windows-1252 decoder, not as UTF-8, or track names such as "Autódromo" lose
their accents.

## Example

```rust
use race_refinery_ingest::ibt_importer_raw::RawIbt;

fn lap_positions(path: &std::path::Path) -> anyhow::Result<Vec<(f64, f64, bool)>> {
    let ibt = RawIbt::open(path)?;
    let time = ibt.var("SessionTime").context("SessionTime")?;   // double
    let pct = ibt.var("LapDistPct").context("LapDistPct")?;      // float
    let pit = ibt.var("OnPitRoad").context("OnPitRoad")?;        // bool
    let cars = ibt.var("CarIdxLapDistPct");                       // float array, optional

    let mut out = Vec::with_capacity(ibt.frame_count());
    for frame in ibt.frames() {
        let t = time.f64(frame).unwrap_or_default();
        let p = pct.f64(frame).unwrap_or_default();
        let on_pit = pit.bool(frame).unwrap_or(false);
        if let Some(cars) = cars {
            let _car_3 = cars.value_at(frame, 3).map(|v| v.as_f64());
        }
        out.push((t, p, on_pit));
    }
    Ok(out)
}
```

(`.context` needs `use anyhow::Context;`.)

## Known problems in `frame_extractor.rs`

The extractor reads every channel with a fixed reader (`read_f32`, `read_i8` and so on) and turns
any type mismatch into 0. That behaviour comes from `pitwall`'s source. The iRacing types below
are expected values and have **not** yet been checked against a real IBT; use `ibt.vars()` to
confirm them.

- **Always 0, read with `read_i8`:** every channel read this way, including the tire-set counts,
  `PlayerTrackSurface` and `SessionFlags`. IBT files store these as `int` or `bitField`, never
  `char`, and `pitwall` maps an IBT `bitField` to `Int32`.
- **Always 0, `double` read as `float`:** `Lat`, `Lon` and `SessionTime`. `main` read
  `SessionTime` with `read_f64`.
- **Always 0, `bool` read as `float`:** `LapDeltaToBestLapOk`.
- **Fails every import:** the required channel `SessionNumber` is expected to be named
  `SessionNum` in iRacing. If so, `from_schema` fails with "telemetry variable not found".

Moving the importer and both extractors to this reader, reading each channel with `.f64()`,
`.i32()` or `.bool()`, removes this whole class of error.

## Tests

The module's unit tests build small IBT files in memory and cover:

- header and variable table parsing;
- decoding each type by its declared type, including full `double` precision, and refusing to
  turn floats into integers or booleans;
- array elements, stopping at `count`;
- record iteration, counting records from the file length, and capping at the records present;
- session info kept as raw Windows-1252;
- skipping unknown types;
- rejecting a short file, a variable outside the record, a variable table past the end of the
  file, negative sizes and a zero tick rate.

Run them with:

```
cargo test -p race-refinery-ingest --lib ibt_importer_raw -q
```

`crates/race-refinery-ingest/tests/ibt_importer_raw.rs` checks the reader against a real IBT. No
IBT is checked in, so it reads the file named by the `RACE_REFINERY_TEST_IBT` environment variable
and skips when that is not set. It prints the header, every channel with its type, and the stored
type of each channel `FastFrameExtractor` reads, and checks that `SessionTime` never goes back and
`LapDistPct` stays in range:

```
$env:RACE_REFINERY_TEST_IBT = "<path to an .ibt file>"
cargo test -p race-refinery-ingest --test ibt_importer_raw -- --nocapture
```

The crate builds only once `race-refinery-analysis` compiles again.

## Not done yet

- The importer, `FastFrameExtractor` and `TrafficSampler` have not been switched to this reader.
- The reader has not been run on a real IBT file.
- `docs/ANALYSIS.md` (the "Parse" row of its pipeline table) still names `pitwall` as the IBT
  parser. Update it when the importer moves over. Live telemetry (`docs/LIVE_TELEMETRY.md`) reads
  shared memory through `pitwall` and is not affected by this reader.
