# Native IBT reader (`ibt_importer_raw`)

`crates/race-refinery-ingest/src/ibt_importer_raw.rs` reads iRacing IBT telemetry files using
only the Rust standard library. It does not use the `pitwall` crate and adds no dependency.

**Status:** this is the IBT reader the import uses. `ibt_importer.rs` opens files with
`RawIbt::open` and walks `ibt.frames()`; `FastFrameExtractor::from_ibt` and
`TrafficSampler::from_ibt` look their channels up with `ibt.var(..)` and read them with `.f32()`,
`.f64()`, `.i32()` and `.bool()`. The `probe_pedals` and `probe_tire_temps` examples in
`src-tauri/examples` use it too.

The session YAML is read by `session_yaml.rs` (see "Session YAML" below), so the ingest crate
no longer depends on `pitwall`. Only live telemetry from shared memory (`race-refinery-live`)
still uses it.

## Why it exists

`pitwall` decodes a value only when the type asked for matches the type the file declares
exactly; otherwise it returns an error. The old `frame_extractor.rs` turned every such error into
`0` (`unwrap_or(0.0)`), so a channel read with the wrong width was silently zero on every frame.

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

The first two blocks have fixed positions. The header holds the offsets of everything else. The
variable headers work like column definitions and each record like a row, so a channel is found by
looking up its header, never at a hardcoded position:

```
buf_offset + record * buf_len + var.offset + element * type_size
```

The constants at the top of `ibt_importer_raw.rs` describe these blocks:

| Constant              | Value | What it is                                                      |
|-----------------------|-------|-----------------------------------------------------------------|
| `HEADER_LEN`          | 112   | Size of `irsdk_header`, and so the offset of the sub-header     |
| `DISK_SUB_HEADER_LEN` | 32    | Size of `irsdk_diskSubHeader`                                   |
| `VAR_HEADER_LEN`      | 144   | Size of one `irsdk_varHeader`                                   |
| `MAX_STRING`          | 32    | Width of a variable's name and unit (`IRSDK_MAX_STRING`)        |
| `MAX_DESC`            | 64    | Width of a variable's description (`IRSDK_MAX_DESC`)            |
| `MAX_VARS`            | 4096  | This reader's own safety limit, not part of the format          |

### Main header (`HEADER_LEN`)

Ten `i32` fields, 8 bytes of padding and four 16-byte buffer entries: 40 + 8 + 64 = 112.

| Offset | Field               | Meaning                                                    |
|--------|---------------------|------------------------------------------------------------|
| 0      | `ver`               | Format version                                             |
| 4      | `status`            | Connection status, mainly useful live                      |
| 8      | `tickRate`          | Records per second, normally 60; must be above 0           |
| 12     | `sessionInfoUpdate` | Counts changes to the session YAML, mainly useful live     |
| 16     | `sessionInfoLen`    | Session YAML size in bytes                                 |
| 20     | `sessionInfoOffset` | Session YAML position                                      |
| 24     | `numVars`           | Number of variable headers                                 |
| 28     | `varHeaderOffset`   | Position of the variable headers                           |
| 32     | `numBuf`            | Number of buffers in use                                   |
| 36     | `bufLen`            | Bytes per record                                           |
| 40     | padding             | 8 bytes                                                    |
| 48     | `varBuf[4]`         | Each `tickCount` (`i32`), `bufOffset` (`i32`), 8 bytes of padding |

The live SDK rotates between the buffers so that readers do not collide with the writer. A file
does not need that: the reader uses only `varBuf[0].bufOffset`, at byte 52, as the start of the
records.

### Disk sub-header (`DISK_SUB_HEADER_LEN`)

Exists only in files, not in live shared memory. Offsets are from the start of the file.

| Offset | Type  | Field                | Meaning                               |
|--------|-------|----------------------|---------------------------------------|
| 112    | `i64` | `sessionStartDate`   | Unix time the session started         |
| 120    | `f64` | `sessionStartTime`   | Seconds                               |
| 128    | `f64` | `sessionEndTime`     | Seconds                               |
| 136    | `i32` | `sessionLapCount`    | Laps                                  |
| 140    | `i32` | `sessionRecordCount` | Records written; 0 while still recording |

A file shorter than the two headers together (144 bytes) is rejected.

### Variable header (`VAR_HEADER_LEN`)

Entry `i` starts at `var_header_offset + i * 144`. That this equals the size of the two fixed
headers together is a coincidence.

| Offset | Bytes | Field         | Meaning                                                    |
|--------|-------|---------------|------------------------------------------------------------|
| 0      | 4     | `type`        | Variable type, see below                                   |
| 4      | 4     | `offset`      | Position inside each record, not in the file               |
| 8      | 4     | `count`       | Number of elements; more than 1 for arrays                 |
| 12     | 1     | `countAsTime` | The array holds successive samples in time, not one value per car |
| 13     | 3     | padding       |                                                            |
| 16     | 32    | `name`        | Exact iRacing name, such as `LapDistPct`                   |
| 48     | 64    | `desc`        | Description                                                |
| 112    | 32    | `unit`        | Unit, such as `m/s`                                        |

`MAX_STRING` and `MAX_DESC` are storage widths, not text lengths: the text ends at the first NUL,
or fills the field when there is none.

`MAX_VARS` stops a corrupt `numVars` early with a clear error. The variable table is also checked
against the file length before anything is allocated. Raise the limit if iRacing ever writes more
than 4096 variables.

### Variable types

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

Look each channel up once, before the record loop, and keep the `VarHeader`, as
`FastFrameExtractor::from_ibt` does.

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

## Session YAML (`session_yaml`)

`crates/race-refinery-ingest/src/session_yaml.rs` reads the decoded session YAML, also using only
`std`. `SessionYaml::parse(&yaml)` returns the fields the importer uses:

| Field                | From                                                      |
|----------------------|-----------------------------------------------------------|
| `track_display_name` | `WeekendInfo.TrackDisplayName`                            |
| `track_config_name`  | `WeekendInfo.TrackConfigName` (`None` when empty)         |
| `sessions`           | `SessionInfo.Sessions[]`: `SessionNum`, `SessionType`, `SessionName` |
| `driver_car_idx`     | `DriverInfo.DriverCarIdx`                                 |
| `drivers`            | `DriverInfo.Drivers[]`: `CarIdx`, `CarScreenName`, `CarPath` |
| `sectors`            | `SplitTimeInfo.Sectors[]`: `SectorNum`, `SectorStartPct`  |

It is not a general YAML parser. It reads iRacing's layout: indented `Key: value` lines, nested
maps under a `Key:` line, and lists of maps whose items start with `- ` (at the key's column or
deeper). iRacing writes free-text values such as `TeamName`, `UserName` and `CarDesignStr`
without quotes, so a value like `Team: "Fast" & Co` or `,ff0000` is not valid YAML and breaks a
general parser. Here a value is everything after the first `": "` to the end of the line, taken
verbatim (one pair of surrounding quotes is removed), so it cannot change the structure.

Parsing fails only when there is no `WeekendInfo` section. A list entry without its number
(`SessionNum`, `CarIdx`, `SectorNum`) is left out, and lines that fit nowhere are skipped. Empty
names are `None`, so the car name falls back from `CarScreenName` to `CarPath`, and a session
label from `SessionName` to `SessionType`.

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

## How the import reads channels

`frame_extractor.rs` keeps its small `read_f32` / `read_f64` / `read_i32` / `read_bool` helpers,
now thin wrappers over `.f32()`, `.f64()`, `.i32()` and `.bool()`. Each value is decoded by its
declared type before it is converted, so a `double` such as `SessionTime`, `Lat` or `Lon` keeps its
full precision, and a `float` read as `f64` (or an `int` read as `f32`) is widened, not zeroed.
The helpers fall back to 0 or `false` only when the stored type cannot give the number asked for:
a `float` or `double` asked for as an integer or a flag.

`traffic_sampler.rs` reads the per-car arrays (`CarIdxLapDistPct`, `CarIdxOnPitRoad`) element by
element with `value_at`. If any element is missing or has the wrong type, the whole array is
treated as absent for that frame, so it is skipped rather than read as zeros.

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

`session_yaml`'s unit tests parse a block shaped like iRacing's, with nested result lists,
unquoted values containing `: `, quotes and leading commas, empty values, CRLF line endings,
entries missing their number and stray lines:

```
cargo test -p race-refinery-ingest --lib session_yaml -q
```

To check both readers against real IBTs, run the ignored tests in `ibt_importer.rs`. They read up
to 20 files from the local iRacing telemetry folder and print each file's track, car, session
labels and sector count:

```
cargo test -p race-refinery-ingest --lib local_ibts -- --ignored --nocapture
```

Or run either probe example on one file:

```
cargo run -p race-refinery-desktop --example probe_pedals -- "<path to an .ibt file>"
cargo run -p race-refinery-desktop --example probe_tire_temps -- "<path to an .ibt file>"
```

## Not done yet

- No automated test in CI runs the readers on a real IBT, because none is checked in. A planned
  integration test, `crates/race-refinery-ingest/tests/ibt_importer_raw.rs`, would read the file
  named by `RACE_REFINERY_TEST_IBT` and skip when that is not set; it has not been written.
- Live telemetry (`docs/LIVE_TELEMETRY.md`) reads shared memory through `pitwall` and is not
  affected by these readers.
