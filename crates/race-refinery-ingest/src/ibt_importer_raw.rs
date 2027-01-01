//! Native reader for iRacing IBT telemetry files, using only `std`.
//!
//! An IBT file follows the layout of the iRacing SDK's disk format (all values
//! little-endian):
//!
//! | Offset                | Block                                                  |
//! |-----------------------|--------------------------------------------------------|
//! | 0                     | `irsdk_header`, 112 bytes                              |
//! | 112                   | `irsdk_diskSubHeader`, 32 bytes                        |
//! | `var_header_offset`   | `num_vars` variable headers, 144 bytes each            |
//! | `session_info_offset` | session YAML, `session_info_len` bytes, Windows-1252   |
//! | `buf_offset`          | telemetry records, `buf_len` bytes each, one per tick  |
//!
//! Every value is decoded by the type its variable header declares (`char`,
//! `bool`, `int`, `bitField`, `float`, `double`). A caller asks for the number
//! it wants (`f64`, `i32`, `bool`) and the conversion is made from the real
//! type, so a `double` such as `Lat` or `SessionTime` is never read as four
//! bytes of a `float`, and a channel is never replaced by a silent zero because
//! the caller guessed its width wrong.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

/// `irsdk_header`: ten `i32` fields, two `i32` of padding, four `irsdk_varBuf`.
const HEADER_LEN: usize = 112;
/// `irsdk_diskSubHeader`: start date (`i64`), start and end time (`f64`), lap and record counts (`i32`).
const DISK_SUB_HEADER_LEN: usize = 32;
/// `irsdk_varHeader`: type, offset, count, countAsTime + 3 pad, name[32], desc[64], unit[32].
const VAR_HEADER_LEN: usize = 144;
const MAX_STRING: usize = 32;
const MAX_DESC: usize = 64;
/// A corrupt header must not be able to ask for an absurd number of variables.
const MAX_VARS: usize = 4096;

/// Why an IBT file could not be read.
#[derive(Debug)]
pub enum IbtError {
    Io(std::io::Error),
    /// The file ends before a block the header points to.
    Truncated {
        what: &'static str,
        needed: usize,
        len: usize,
    },
    /// A header field holds a value no valid IBT file has.
    Invalid(String),
}

impl fmt::Display for IbtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "read IBT: {e}"),
            Self::Truncated { what, needed, len } => {
                write!(
                    f,
                    "IBT truncated: {what} needs {needed} bytes, file has {len}"
                )
            }
            Self::Invalid(msg) => write!(f, "invalid IBT: {msg}"),
        }
    }
}

impl std::error::Error for IbtError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for IbtError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

type Result<T> = std::result::Result<T, IbtError>;

/// The type a variable declares in its header (`irsdk_VarType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarType {
    Char,
    Bool,
    Int,
    BitField,
    Float,
    Double,
}

impl VarType {
    fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Char),
            1 => Some(Self::Bool),
            2 => Some(Self::Int),
            3 => Some(Self::BitField),
            4 => Some(Self::Float),
            5 => Some(Self::Double),
            _ => None,
        }
    }

    /// Bytes one element of this type takes in a record.
    pub fn size(self) -> usize {
        match self {
            Self::Char | Self::Bool => 1,
            Self::Int | Self::BitField | Self::Float => 4,
            Self::Double => 8,
        }
    }
}

/// One element of a variable, in the type the file stores it as.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    Char(u8),
    Bool(bool),
    Int(i32),
    BitField(u32),
    Float(f32),
    Double(f64),
}

impl Value {
    /// Any value as a number; `bool` is 0 or 1.
    pub fn as_f64(self) -> f64 {
        match self {
            Self::Char(c) => f64::from(c),
            Self::Bool(b) => f64::from(u8::from(b)),
            Self::Int(i) => f64::from(i),
            Self::BitField(b) => f64::from(b),
            Self::Float(f) => f64::from(f),
            Self::Double(d) => d,
        }
    }

    /// An integer-typed value as `i32`. `None` for `float` and `double`, which
    /// would otherwise be truncated without anyone noticing.
    pub fn as_i32(self) -> Option<i32> {
        match self {
            Self::Char(c) => Some(i32::from(c)),
            Self::Bool(b) => Some(i32::from(b)),
            Self::Int(i) => Some(i),
            Self::BitField(b) => Some(b as i32),
            Self::Float(_) | Self::Double(_) => None,
        }
    }

    /// A `bool`, or an integer-typed value as "non-zero". `None` for floats.
    pub fn as_bool(self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(b),
            Self::Char(c) => Some(c != 0),
            Self::Int(i) => Some(i != 0),
            Self::BitField(b) => Some(b != 0),
            Self::Float(_) | Self::Double(_) => None,
        }
    }

    /// The raw bits of a `bitField` (or `int`) value, for flag masks.
    pub fn as_bits(self) -> Option<u32> {
        match self {
            Self::BitField(b) => Some(b),
            Self::Int(i) => Some(i as u32),
            _ => None,
        }
    }
}

/// A telemetry variable (channel) as its header describes it.
#[derive(Debug, Clone, PartialEq)]
pub struct VarHeader {
    pub name: String,
    pub desc: String,
    pub unit: String,
    pub var_type: VarType,
    /// Byte offset of element 0 inside each record.
    pub offset: usize,
    /// Number of elements; more than one for per-car arrays such as `CarIdxLapDistPct`.
    pub count: usize,
    pub count_as_time: bool,
}

impl VarHeader {
    /// Element `index` of this variable in one record, in its stored type.
    pub fn value_at(&self, frame: &[u8], index: usize) -> Option<Value> {
        if index >= self.count {
            return None;
        }
        let size = self.var_type.size();
        let start = self.offset + index * size;
        let b = frame.get(start..start + size)?;
        Some(match self.var_type {
            VarType::Char => Value::Char(b[0]),
            VarType::Bool => Value::Bool(b[0] != 0),
            VarType::Int => Value::Int(i32::from_le_bytes(b.try_into().ok()?)),
            VarType::BitField => Value::BitField(u32::from_le_bytes(b.try_into().ok()?)),
            VarType::Float => Value::Float(f32::from_le_bytes(b.try_into().ok()?)),
            VarType::Double => Value::Double(f64::from_le_bytes(b.try_into().ok()?)),
        })
    }

    /// Element 0 of this variable in one record.
    pub fn value(&self, frame: &[u8]) -> Option<Value> {
        self.value_at(frame, 0)
    }

    /// Element 0 as `f64`, whatever its stored type.
    pub fn f64(&self, frame: &[u8]) -> Option<f64> {
        self.value(frame).map(Value::as_f64)
    }

    /// Element 0 as `f32`, whatever its stored type (a `double` loses precision).
    pub fn f32(&self, frame: &[u8]) -> Option<f32> {
        self.f64(frame).map(|v| v as f32)
    }

    /// Element 0 as `i32`; `None` when the variable is a `float` or `double`.
    pub fn i32(&self, frame: &[u8]) -> Option<i32> {
        self.value(frame).and_then(Value::as_i32)
    }

    /// Element 0 as `bool`; `None` when the variable is a `float` or `double`.
    pub fn bool(&self, frame: &[u8]) -> Option<bool> {
        self.value(frame).and_then(Value::as_bool)
    }
}

/// `irsdk_header` and `irsdk_diskSubHeader` together.
#[derive(Debug, Clone, PartialEq)]
pub struct IbtHeader {
    pub version: i32,
    pub status: i32,
    pub tick_rate: i32,
    pub session_info_update: i32,
    pub session_info_len: usize,
    pub session_info_offset: usize,
    pub num_vars: usize,
    pub var_header_offset: usize,
    pub num_buf: i32,
    pub buf_len: usize,
    /// Where the first record starts (`varBuf[0].bufOffset`).
    pub buf_offset: usize,
    /// Unix time the session started.
    pub session_start_date: i64,
    pub session_start_time: f64,
    pub session_end_time: f64,
    pub session_lap_count: i32,
    /// Records iRacing says it wrote; 0 while a file is still being recorded.
    pub session_record_count: usize,
}

/// An IBT file loaded into memory, with its variables indexed by name.
#[derive(Debug)]
pub struct RawIbt {
    header: IbtHeader,
    vars: Vec<VarHeader>,
    by_name: HashMap<String, usize>,
    data: Vec<u8>,
    frame_count: usize,
}

impl RawIbt {
    /// Read and check a whole IBT file.
    pub fn open(path: &Path) -> Result<Self> {
        Self::from_bytes(std::fs::read(path)?)
    }

    /// Check and index IBT bytes already in memory.
    pub fn from_bytes(data: Vec<u8>) -> Result<Self> {
        let header = parse_header(&data)?;
        let vars = parse_vars(&data, &header)?;
        let mut by_name = HashMap::with_capacity(vars.len());
        for (i, v) in vars.iter().enumerate() {
            by_name.entry(v.name.clone()).or_insert(i);
        }

        // A file cut short (or still being written) may end inside a record:
        // count only whole records, and never more than the header promises.
        let available = (data.len() - header.buf_offset) / header.buf_len;
        let frame_count = if header.session_record_count > 0 {
            header.session_record_count.min(available)
        } else {
            available
        };

        Ok(Self {
            header,
            vars,
            by_name,
            data,
            frame_count,
        })
    }

    pub fn header(&self) -> &IbtHeader {
        &self.header
    }

    /// Every variable of a known type, in header order.
    pub fn vars(&self) -> &[VarHeader] {
        &self.vars
    }

    /// A variable by its exact iRacing name, such as `"LapDistPct"`.
    pub fn var(&self, name: &str) -> Option<&VarHeader> {
        self.by_name.get(name).map(|&i| &self.vars[i])
    }

    /// Records per second (60 for a normal IBT).
    pub fn tick_rate(&self) -> f64 {
        f64::from(self.header.tick_rate)
    }

    /// Whole telemetry records in the file.
    pub fn frame_count(&self) -> usize {
        self.frame_count
    }

    /// Record `index`, `buf_len` bytes long.
    pub fn frame(&self, index: usize) -> Option<&[u8]> {
        if index >= self.frame_count {
            return None;
        }
        let start = self.header.buf_offset + index * self.header.buf_len;
        self.data.get(start..start + self.header.buf_len)
    }

    /// Every record in order.
    pub fn frames(&self) -> std::slice::ChunksExact<'_, u8> {
        let start = self.header.buf_offset;
        let end = start + self.frame_count * self.header.buf_len;
        self.data[start..end].chunks_exact(self.header.buf_len)
    }

    /// The session YAML exactly as stored (Windows-1252), without trailing NULs.
    /// Decode it with the caller's 1252 decoder, not as UTF-8.
    pub fn session_info_bytes(&self) -> &[u8] {
        let start = self.header.session_info_offset;
        let raw = &self.data[start..start + self.header.session_info_len];
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        &raw[..end]
    }
}

fn le_i32(data: &[u8], at: usize) -> i32 {
    i32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

fn le_i64(data: &[u8], at: usize) -> i64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&data[at..at + 8]);
    i64::from_le_bytes(b)
}

fn le_f64(data: &[u8], at: usize) -> f64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&data[at..at + 8]);
    f64::from_le_bytes(b)
}

/// A header field that is a size or an offset, so must not be negative.
fn size_field(value: i32, field: &str) -> Result<usize> {
    usize::try_from(value).map_err(|_| IbtError::Invalid(format!("{field} is {value}")))
}

/// `start + len` as a range end, failing if it overflows or passes the end of the file.
fn checked_end(start: usize, len: usize, file_len: usize, what: &'static str) -> Result<usize> {
    let end = start
        .checked_add(len)
        .ok_or_else(|| IbtError::Invalid(format!("{what} range overflows")))?;
    if end > file_len {
        return Err(IbtError::Truncated {
            what,
            needed: end,
            len: file_len,
        });
    }
    Ok(end)
}

/// NUL-terminated fixed-width text. Names and units are ASCII; descriptions
/// may hold Windows-1252, which this maps byte for byte (close enough for labels).
fn fixed_str(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    bytes[..end].iter().map(|&b| char::from(b)).collect()
}

fn parse_header(data: &[u8]) -> Result<IbtHeader> {
    checked_end(
        0,
        HEADER_LEN + DISK_SUB_HEADER_LEN,
        data.len(),
        "file header",
    )?;

    let header = IbtHeader {
        version: le_i32(data, 0),
        status: le_i32(data, 4),
        tick_rate: le_i32(data, 8),
        session_info_update: le_i32(data, 12),
        session_info_len: size_field(le_i32(data, 16), "sessionInfoLen")?,
        session_info_offset: size_field(le_i32(data, 20), "sessionInfoOffset")?,
        num_vars: size_field(le_i32(data, 24), "numVars")?,
        var_header_offset: size_field(le_i32(data, 28), "varHeaderOffset")?,
        num_buf: le_i32(data, 32),
        buf_len: size_field(le_i32(data, 36), "bufLen")?,
        // 40..48 is padding; varBuf[0] is { tickCount, bufOffset, pad[2] } at 48.
        buf_offset: size_field(le_i32(data, 52), "varBuf[0].bufOffset")?,
        session_start_date: le_i64(data, HEADER_LEN),
        session_start_time: le_f64(data, HEADER_LEN + 8),
        session_end_time: le_f64(data, HEADER_LEN + 16),
        session_lap_count: le_i32(data, HEADER_LEN + 24),
        session_record_count: size_field(le_i32(data, HEADER_LEN + 28), "sessionRecordCount")?,
    };

    if header.tick_rate <= 0 {
        return Err(IbtError::Invalid(format!(
            "tickRate is {}",
            header.tick_rate
        )));
    }
    if header.buf_len == 0 {
        return Err(IbtError::Invalid("bufLen is 0".into()));
    }
    if header.num_vars > MAX_VARS {
        return Err(IbtError::Invalid(format!("numVars is {}", header.num_vars)));
    }
    checked_end(
        header.session_info_offset,
        header.session_info_len,
        data.len(),
        "session info",
    )?;
    checked_end(header.buf_offset, 0, data.len(), "telemetry records")?;
    Ok(header)
}

fn parse_vars(data: &[u8], header: &IbtHeader) -> Result<Vec<VarHeader>> {
    let table_len = header.num_vars * VAR_HEADER_LEN;
    checked_end(
        header.var_header_offset,
        table_len,
        data.len(),
        "variable headers",
    )?;

    let mut vars = Vec::with_capacity(header.num_vars);
    for i in 0..header.num_vars {
        let at = header.var_header_offset + i * VAR_HEADER_LEN;
        let raw_type = le_i32(data, at);
        let name_at = at + 16;
        let name = fixed_str(&data[name_at..name_at + MAX_STRING]);

        // A type newer than this reader knows: skip the channel, keep the file.
        let Some(var_type) = VarType::from_raw(raw_type) else {
            continue;
        };

        let offset = size_field(le_i32(data, at + 4), "variable offset")?;
        let count = size_field(le_i32(data, at + 8), "variable count")?;
        let end = count
            .checked_mul(var_type.size())
            .and_then(|len| offset.checked_add(len));
        if count == 0 || end.is_none_or(|end| end > header.buf_len) {
            return Err(IbtError::Invalid(format!(
                "variable '{name}' ({count} x {var_type:?} at {offset}) does not fit a {}-byte record",
                header.buf_len
            )));
        }

        let desc_at = name_at + MAX_STRING;
        let unit_at = desc_at + MAX_DESC;
        vars.push(VarHeader {
            desc: fixed_str(&data[desc_at..unit_at]),
            unit: fixed_str(&data[unit_at..unit_at + MAX_STRING]),
            name,
            var_type,
            offset,
            count,
            count_as_time: data[at + 12] != 0,
        });
    }
    Ok(vars)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (name, irsdk type, offset in record, count)
    type TestVar<'a> = (&'a str, i32, i32, i32);

    fn put_i32(d: &mut [u8], at: usize, v: i32) {
        d[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// A minimal IBT: header, sub-header, var headers, session YAML, records.
    fn build(
        vars: &[TestVar],
        buf_len: usize,
        records: &[Vec<u8>],
        record_count: i32,
        yaml: &[u8],
    ) -> Vec<u8> {
        let var_off = HEADER_LEN + DISK_SUB_HEADER_LEN;
        let si_off = var_off + vars.len() * VAR_HEADER_LEN;
        let buf_off = si_off + yaml.len();
        let mut d = vec![0u8; buf_off];
        put_i32(&mut d, 0, 2);
        put_i32(&mut d, 8, 60);
        put_i32(&mut d, 16, yaml.len() as i32);
        put_i32(&mut d, 20, si_off as i32);
        put_i32(&mut d, 24, vars.len() as i32);
        put_i32(&mut d, 28, var_off as i32);
        put_i32(&mut d, 32, 1);
        put_i32(&mut d, 36, buf_len as i32);
        put_i32(&mut d, 52, buf_off as i32);
        d[HEADER_LEN..HEADER_LEN + 8].copy_from_slice(&1_765_000_000i64.to_le_bytes());
        d[HEADER_LEN + 16..HEADER_LEN + 24].copy_from_slice(&900.5f64.to_le_bytes());
        put_i32(&mut d, HEADER_LEN + 24, 7);
        put_i32(&mut d, HEADER_LEN + 28, record_count);
        for (i, (name, ty, offset, count)) in vars.iter().enumerate() {
            let at = var_off + i * VAR_HEADER_LEN;
            put_i32(&mut d, at, *ty);
            put_i32(&mut d, at + 4, *offset);
            put_i32(&mut d, at + 8, *count);
            d[at + 16..at + 16 + name.len()].copy_from_slice(name.as_bytes());
            d[at + 112..at + 113].copy_from_slice(b"m");
        }
        d[si_off..buf_off].copy_from_slice(yaml);
        for r in records {
            assert_eq!(r.len(), buf_len);
            d.extend_from_slice(r);
        }
        d
    }

    const VARS: &[TestVar] = &[
        ("SessionTime", 5, 0, 1),
        ("Lat", 5, 8, 1),
        ("Speed", 4, 16, 1),
        ("Gear", 2, 20, 1),
        ("SessionFlags", 3, 24, 1),
        ("OnPitRoad", 1, 28, 1),
        ("Skies", 0, 29, 1),
        ("CarIdxLapDistPct", 4, 32, 3),
    ];
    const BUF_LEN: usize = 44;

    /// One record's values, laid out as `VARS` describes.
    #[derive(Default)]
    struct Rec {
        t: f64,
        lat: f64,
        speed: f32,
        gear: i32,
        flags: u32,
        pit: bool,
        skies: u8,
        pcts: [f32; 3],
    }

    fn record(v: Rec) -> Vec<u8> {
        let mut r = vec![0u8; BUF_LEN];
        r[0..8].copy_from_slice(&v.t.to_le_bytes());
        r[8..16].copy_from_slice(&v.lat.to_le_bytes());
        r[16..20].copy_from_slice(&v.speed.to_le_bytes());
        r[20..24].copy_from_slice(&v.gear.to_le_bytes());
        r[24..28].copy_from_slice(&v.flags.to_le_bytes());
        r[28] = u8::from(v.pit);
        r[29] = v.skies;
        for (i, p) in v.pcts.iter().enumerate() {
            r[32 + i * 4..36 + i * 4].copy_from_slice(&p.to_le_bytes());
        }
        r
    }

    fn sample() -> RawIbt {
        let records = vec![
            record(Rec {
                lat: 51.356_789_012_345,
                flags: 0x0004_0000,
                pit: true,
                skies: 1,
                pcts: [0.1, 0.2, 0.3],
                ..Rec::default()
            }),
            record(Rec {
                t: 1.0 / 60.0,
                lat: 51.356_789_5,
                speed: 42.5,
                gear: -1,
                flags: 0x0001,
                skies: 3,
                pcts: [0.11, 0.21, 0.31],
                ..Rec::default()
            }),
        ];
        RawIbt::from_bytes(build(
            VARS,
            BUF_LEN,
            &records,
            2,
            b"---\nWeekendInfo:\n TrackName: x\n...\n\0\0",
        ))
        .unwrap()
    }

    #[test]
    fn reads_header_and_variable_table() {
        let ibt = sample();
        let h = ibt.header();
        assert_eq!(h.version, 2);
        assert_eq!(ibt.tick_rate(), 60.0);
        assert_eq!(h.session_start_date, 1_765_000_000);
        assert_eq!(h.session_end_time, 900.5);
        assert_eq!(h.session_lap_count, 7);
        assert_eq!(ibt.frame_count(), 2);
        assert_eq!(ibt.vars().len(), VARS.len());
        let lat = ibt.var("Lat").unwrap();
        assert_eq!(lat.var_type, VarType::Double);
        assert_eq!(lat.offset, 8);
        assert_eq!(lat.unit, "m");
        assert!(ibt.var("NoSuchVar").is_none());
    }

    #[test]
    fn decodes_each_value_by_its_declared_type() {
        let ibt = sample();
        let f = ibt.frame(0).unwrap();
        // A double keeps its full precision.
        assert_eq!(ibt.var("Lat").unwrap().f64(f), Some(51.356_789_012_345));
        assert_eq!(
            ibt.var("Speed").unwrap().value(ibt.frame(1).unwrap()),
            Some(Value::Float(42.5))
        );
        assert_eq!(
            ibt.var("Gear").unwrap().i32(ibt.frame(1).unwrap()),
            Some(-1)
        );
        assert_eq!(
            ibt.var("SessionFlags")
                .unwrap()
                .value(f)
                .and_then(Value::as_bits),
            Some(0x0004_0000)
        );
        assert_eq!(ibt.var("OnPitRoad").unwrap().bool(f), Some(true));
        assert_eq!(ibt.var("Skies").unwrap().i32(f), Some(1));
        // A float is not silently truncated to an integer or a bool.
        assert_eq!(ibt.var("Speed").unwrap().i32(f), None);
        assert_eq!(ibt.var("Lat").unwrap().bool(f), None);
    }

    #[test]
    fn reads_array_elements_and_stops_at_count() {
        let ibt = sample();
        let pct = ibt.var("CarIdxLapDistPct").unwrap();
        let f = ibt.frame(1).unwrap();
        assert_eq!(pct.count, 3);
        assert_eq!(pct.value_at(f, 2), Some(Value::Float(0.31)));
        assert_eq!(pct.value_at(f, 3), None);
    }

    #[test]
    fn iterates_records_in_order() {
        let ibt = sample();
        let t = ibt.var("SessionTime").unwrap();
        let times: Vec<f64> = ibt.frames().map(|f| t.f64(f).unwrap()).collect();
        assert_eq!(times, vec![0.0, 1.0 / 60.0]);
        assert!(ibt.frame(2).is_none());
    }

    #[test]
    fn counts_records_from_file_length_when_header_has_none() {
        let r = record(Rec::default());
        let mut bytes = build(VARS, BUF_LEN, &[r.clone(), r.clone(), r], 0, b"");
        // A partly written fourth record is ignored.
        bytes.extend_from_slice(&[0u8; 10]);
        assert_eq!(RawIbt::from_bytes(bytes).unwrap().frame_count(), 3);
    }

    #[test]
    fn caps_record_count_at_the_records_present() {
        let r = record(Rec::default());
        let bytes = build(VARS, BUF_LEN, &[r], 500, b"");
        assert_eq!(RawIbt::from_bytes(bytes).unwrap().frame_count(), 1);
    }

    #[test]
    fn keeps_session_info_as_raw_windows_1252() {
        let r = record(Rec::default());
        // "Autódromo" in Windows-1252: ó is the single byte 0xF3.
        let yaml = b"TrackName: Aut\xF3dromo\n\0\0\0";
        let ibt = RawIbt::from_bytes(build(VARS, BUF_LEN, &[r], 1, yaml)).unwrap();
        assert_eq!(ibt.session_info_bytes(), b"TrackName: Aut\xF3dromo\n");
    }

    #[test]
    fn skips_variables_of_unknown_type() {
        let vars: &[TestVar] = &[("Future", 9, 0, 1), ("Speed", 4, 0, 1)];
        let ibt = RawIbt::from_bytes(build(vars, 4, &[vec![0; 4]], 1, b"")).unwrap();
        assert!(ibt.var("Future").is_none());
        assert!(ibt.var("Speed").is_some());
    }

    #[test]
    fn rejects_a_file_shorter_than_its_header() {
        assert!(matches!(
            RawIbt::from_bytes(vec![0u8; 100]),
            Err(IbtError::Truncated {
                what: "file header",
                ..
            })
        ));
    }

    #[test]
    fn rejects_a_variable_outside_the_record() {
        let vars: &[TestVar] = &[("Lat", 5, 0, 1)];
        // An 8-byte double in a 4-byte record.
        let err = RawIbt::from_bytes(build(vars, 4, &[vec![0; 4]], 1, b"")).unwrap_err();
        assert!(
            matches!(err, IbtError::Invalid(ref m) if m.contains("'Lat'")),
            "{err}"
        );
    }

    #[test]
    fn rejects_a_variable_table_past_the_end_of_the_file() {
        let mut bytes = build(VARS, BUF_LEN, &[], 0, b"");
        put_i32(&mut bytes, 24, 1000);
        assert!(matches!(
            RawIbt::from_bytes(bytes),
            Err(IbtError::Truncated {
                what: "variable headers",
                ..
            })
        ));
    }

    #[test]
    fn rejects_negative_sizes_and_a_zero_tick_rate() {
        let mut bytes = build(VARS, BUF_LEN, &[], 0, b"");
        put_i32(&mut bytes, 36, -1);
        assert!(matches!(
            RawIbt::from_bytes(bytes),
            Err(IbtError::Invalid(_))
        ));

        let mut bytes = build(VARS, BUF_LEN, &[], 0, b"");
        put_i32(&mut bytes, 8, 0);
        assert!(matches!(
            RawIbt::from_bytes(bytes),
            Err(IbtError::Invalid(_))
        ));
    }
}
