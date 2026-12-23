//! Reader for an IBT's session-info YAML, using only `std`.
//!
//! iRacing writes this block as plain indented YAML: `Key: value` lines,
//! nested maps indented under a `Key:` line, and lists of maps whose items
//! start with `- `. Free-text values (team names, user names, livery strings)
//! are written without quotes, so a value such as `TeamName: Fast: Racing` or
//! `CarDesignStr: ,ff0000` is not valid YAML and breaks a general YAML parser.
//!
//! This reader reads only that layout. A value is everything after the first
//! `": "` up to the end of its line, taken verbatim, so punctuation inside a
//! value can never change the structure. Lines that fit nowhere are skipped
//! rather than failing the whole block.

use anyhow::{bail, Result};
use race_refinery_analysis::SectorBoundary;

/// The parts of the session YAML the importer uses.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionYaml {
    /// `WeekendInfo.TrackDisplayName`.
    pub track_display_name: String,
    /// `WeekendInfo.TrackConfigName`; `None` when absent or empty.
    pub track_config_name: Option<String>,
    /// `SessionInfo.Sessions`.
    pub sessions: Vec<SessionEntry>,
    /// `DriverInfo.DriverCarIdx`: the player's car.
    pub driver_car_idx: Option<i32>,
    /// `DriverInfo.Drivers`.
    pub drivers: Vec<DriverEntry>,
    /// `SplitTimeInfo.Sectors`; empty when the file gives none.
    pub sectors: Vec<SectorBoundary>,
}

/// One iRacing sub-session (practice, qualify, race...).
#[derive(Debug, Clone, PartialEq)]
pub struct SessionEntry {
    pub session_num: i32,
    pub session_type: String,
    /// `None` when absent or empty.
    pub session_name: Option<String>,
}

/// One car in `DriverInfo.Drivers`.
#[derive(Debug, Clone, PartialEq)]
pub struct DriverEntry {
    pub car_idx: i32,
    /// `None` when absent or empty.
    pub car_screen_name: Option<String>,
    /// `None` when absent or empty.
    pub car_path: Option<String>,
}

impl SessionYaml {
    /// Read the fields the importer needs from decoded session YAML.
    ///
    /// Fails only when there is no `WeekendInfo` section. A list entry that
    /// lacks its number (`SessionNum`, `CarIdx`, `SectorNum`) is left out.
    pub fn parse(yaml: &str) -> Result<Self> {
        let doc = parse_document(yaml);
        let Some(weekend) = doc.get("WeekendInfo") else {
            bail!("session info has no WeekendInfo section");
        };

        let sessions = doc
            .get("SessionInfo")
            .map(|s| s.list("Sessions"))
            .unwrap_or_default()
            .iter()
            .filter_map(|s| {
                Some(SessionEntry {
                    session_num: s.i32("SessionNum")?,
                    session_type: s.str("SessionType").unwrap_or_default().to_string(),
                    session_name: s.text("SessionName"),
                })
            })
            .collect();

        let driver_info = doc.get("DriverInfo");
        let drivers = driver_info
            .map(|d| d.list("Drivers"))
            .unwrap_or_default()
            .iter()
            .filter_map(|d| {
                Some(DriverEntry {
                    car_idx: d.i32("CarIdx")?,
                    car_screen_name: d.text("CarScreenName"),
                    car_path: d.text("CarPath"),
                })
            })
            .collect();

        let sectors = doc
            .get("SplitTimeInfo")
            .map(|s| s.list("Sectors"))
            .unwrap_or_default()
            .iter()
            .filter_map(|s| {
                Some(SectorBoundary {
                    sector_num: s.i32("SectorNum")?,
                    start_pct: s.f64("SectorStartPct")?,
                })
            })
            .collect();

        Ok(Self {
            track_display_name: weekend
                .str("TrackDisplayName")
                .unwrap_or_default()
                .to_string(),
            track_config_name: weekend.text("TrackConfigName"),
            sessions,
            driver_car_idx: driver_info.and_then(|d| d.i32("DriverCarIdx")),
            drivers,
            sectors,
        })
    }
}

/// A parsed YAML value: text, a map in file order, or a list.
#[derive(Debug, Clone, PartialEq)]
enum Node {
    Scalar(String),
    Map(Vec<(String, Node)>),
    List(Vec<Node>),
}

impl Node {
    fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Node::Map(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn str(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Node::Scalar(s) => Some(s),
            _ => None,
        }
    }

    /// A text value, `None` when absent or empty.
    fn text(&self, key: &str) -> Option<String> {
        self.str(key).filter(|s| !s.is_empty()).map(str::to_string)
    }

    fn i32(&self, key: &str) -> Option<i32> {
        self.str(key)?.parse().ok()
    }

    fn f64(&self, key: &str) -> Option<f64> {
        self.str(key)?.parse().ok()
    }

    fn list(&self, key: &str) -> &[Node] {
        match self.get(key) {
            Some(Node::List(items)) => items,
            _ => &[],
        }
    }
}

/// One non-blank line, split into its parts.
#[derive(Debug)]
struct Line<'a> {
    /// Column of the `-` when the line starts a list item.
    item_col: Option<usize>,
    /// Column where the key (or bare text) starts.
    key_col: usize,
    key: &'a str,
    value: &'a str,
    /// The line has no `key:` form, only text.
    bare: bool,
}

fn split_lines(yaml: &str) -> Vec<Line<'_>> {
    yaml.lines()
        .filter_map(|raw| {
            let text = raw.trim_end();
            let mut body = text.trim_start();
            if body.is_empty() || body == "---" || body == "..." || body.starts_with('#') {
                return None;
            }
            let mut key_col = text.len() - body.len();
            let mut item_col = None;
            if body == "-" || body.starts_with("- ") {
                item_col = Some(key_col);
                let rest = body[1..].trim_start();
                key_col += body.len() - rest.len();
                body = rest;
            }
            let (key, value, bare) = match body.find(": ") {
                Some(p) => (&body[..p], body[p + 2..].trim(), false),
                None => match body.strip_suffix(':') {
                    Some(k) => (k, "", false),
                    None => (body, "", true),
                },
            };
            Some(Line {
                item_col,
                key_col,
                key,
                value,
                bare,
            })
        })
        .collect()
}

/// Remove one pair of matching surrounding quotes.
fn unquote(value: &str) -> String {
    let b = value.as_bytes();
    if b.len() >= 2 && (b[0] == b'"' || b[0] == b'\'') && b[b.len() - 1] == b[0] {
        value[1..value.len() - 1].to_string()
    } else {
        value.to_string()
    }
}

fn parse_document(yaml: &str) -> Node {
    let mut parser = Parser {
        lines: split_lines(yaml),
        i: 0,
    };
    let col = parser.lines.first().map_or(0, |l| l.key_col);
    let mut entries = Vec::new();
    while parser.i < parser.lines.len() {
        let before = parser.i;
        if let Node::Map(mut more) = parser.map(col) {
            entries.append(&mut more);
        }
        if parser.i == before {
            parser.i += 1; // a line that fits nowhere
        }
    }
    Node::Map(entries)
}

struct Parser<'a> {
    lines: Vec<Line<'a>>,
    i: usize,
}

impl Parser<'_> {
    /// Entries whose keys start at `col`. The first line may be a list item
    /// (the map is that item's body); a later item line ends the map.
    fn map(&mut self, col: usize) -> Node {
        let mut entries = Vec::new();
        let mut first = true;
        while let Some(line) = self.lines.get(self.i) {
            if line.key_col < col || (line.item_col.is_some() && !first) {
                break;
            }
            first = false;
            self.i += 1;
            if line.key_col > col || line.bare {
                continue; // over-indented or keyless: skip it
            }
            let (key, value) = (line.key.to_string(), line.value);
            let node = if value.is_empty() {
                self.child(col)
            } else {
                Node::Scalar(unquote(value))
            };
            entries.push((key, node));
        }
        Node::Map(entries)
    }

    /// The value of a `Key:` line at `parent_col` with nothing after the colon:
    /// a list (iRacing puts the `-` at the key's own column or deeper), a
    /// deeper map, or empty text.
    fn child(&mut self, parent_col: usize) -> Node {
        match self.lines.get(self.i) {
            Some(Line {
                item_col: Some(dash),
                ..
            }) if *dash >= parent_col => self.list(*dash),
            Some(line) if line.item_col.is_none() && line.key_col > parent_col => {
                self.map(line.key_col)
            }
            _ => Node::Scalar(String::new()),
        }
    }

    /// Items whose `-` is at `dash_col`.
    fn list(&mut self, dash_col: usize) -> Node {
        let mut items = Vec::new();
        while let Some(line) = self.lines.get(self.i) {
            if line.item_col != Some(dash_col) {
                break;
            }
            if line.bare {
                items.push(Node::Scalar(unquote(line.key)));
                self.i += 1;
            } else {
                items.push(self.map(line.key_col));
            }
        }
        Node::List(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shaped like an iRacing session block, including values that are not
    /// valid YAML (an unquoted `: ` in a name, a value starting with a comma).
    const SAMPLE: &str = "---
WeekendInfo:
 TrackName: lagunaseca
 TrackDisplayName: WeatherTech Raceway Laguna Seca
 TrackConfigName: Full Course
 TrackLength: 3.56 km
 WeekendOptions:
  NumStarters: 0
  StartingGrid: single file
 TelemetryOptions:
  TelemetryDiskFile: \"\"

SessionInfo:
 CurrentSessionNum: 1
 Sessions:
 - SessionNum: 0
   SessionLaps: unlimited
   SessionType: Practice
   SessionName: PRACTICE
   ResultsPositions:
   - Position: 1
     CarIdx: 0
     FastestTime: 83.1234
   - Position: 2
     CarIdx: 3
   ResultsFastestLap:
   - CarIdx: 0
     FastestLap: 4
 - SessionNum: 1
   SessionType: Race
   SessionName:
   ResultsPositions:
   ResultsOfficial: 0

CameraInfo:
 Groups:
 - GroupNum: 1
   GroupName: Nose
   Cameras:
   - CameraNum: 1
     CameraName: CamNose

DriverInfo:
 DriverCarIdx: 3
 DriverSetupName: baseline.sto
 Drivers:
 - CarIdx: 0
   UserName: Pace Car
   TeamName: Pace Car
   CarScreenName: safety pcporsche911cup
   CarPath: safety pcporsche911cup
   CarDesignStr: ,ffffff,000000
 - CarIdx: 3
   UserName: A. Driver: Jr
   AbbrevName: Driver, A
   TeamName: Team: \"Fast\" & Co, #1
   CarScreenName: Mazda MX-5 Cup
   CarPath: mx5 mx52016
   CarDesignStr: 0,ff0000,00ff00,0000ff

SplitTimeInfo:
 Sectors:
 - SectorNum: 0
   SectorStartPct: 0.000000
 - SectorNum: 1
   SectorStartPct: 0.354210
 - SectorNum: 2
   SectorStartPct: 0.701553

CarSetup:
 UpdateCount: 1
...
";

    #[test]
    fn reads_track() {
        let y = SessionYaml::parse(SAMPLE).unwrap();
        assert_eq!(y.track_display_name, "WeatherTech Raceway Laguna Seca");
        assert_eq!(y.track_config_name.as_deref(), Some("Full Course"));
    }

    #[test]
    fn reads_sessions_past_nested_result_lists() {
        let y = SessionYaml::parse(SAMPLE).unwrap();
        assert_eq!(
            y.sessions,
            vec![
                SessionEntry {
                    session_num: 0,
                    session_type: "Practice".into(),
                    session_name: Some("PRACTICE".into()),
                },
                SessionEntry {
                    session_num: 1,
                    session_type: "Race".into(),
                    session_name: None,
                },
            ]
        );
    }

    #[test]
    fn reads_drivers_with_unquoted_punctuation() {
        let y = SessionYaml::parse(SAMPLE).unwrap();
        assert_eq!(y.driver_car_idx, Some(3));
        assert_eq!(y.drivers.len(), 2);
        assert_eq!(y.drivers[1].car_idx, 3);
        assert_eq!(
            y.drivers[1].car_screen_name.as_deref(),
            Some("Mazda MX-5 Cup")
        );
        assert_eq!(y.drivers[1].car_path.as_deref(), Some("mx5 mx52016"));
    }

    #[test]
    fn reads_sectors() {
        let y = SessionYaml::parse(SAMPLE).unwrap();
        let got: Vec<(i32, f64)> = y
            .sectors
            .iter()
            .map(|s| (s.sector_num, s.start_pct))
            .collect();
        assert_eq!(got, vec![(0, 0.0), (1, 0.35421), (2, 0.701553)]);
    }

    #[test]
    fn free_text_value_is_kept_verbatim() {
        let doc = parse_document(SAMPLE);
        let drivers = doc.get("DriverInfo").unwrap().list("Drivers");
        assert_eq!(drivers[1].str("UserName"), Some("A. Driver: Jr"));
        assert_eq!(drivers[1].str("TeamName"), Some("Team: \"Fast\" & Co, #1"));
        assert_eq!(drivers[0].str("CarDesignStr"), Some(",ffffff,000000"));
    }

    #[test]
    fn handles_windows_line_endings() {
        let crlf = SAMPLE.replace('\n', "\r\n");
        assert_eq!(
            SessionYaml::parse(&crlf).unwrap(),
            SessionYaml::parse(SAMPLE).unwrap()
        );
    }

    #[test]
    fn empty_config_name_is_none() {
        let y = SessionYaml::parse("WeekendInfo:\n TrackDisplayName: Spa\n TrackConfigName: \n")
            .unwrap();
        assert_eq!(y.track_display_name, "Spa");
        assert_eq!(y.track_config_name, None);
        assert!(y.sessions.is_empty() && y.drivers.is_empty() && y.sectors.is_empty());
    }

    #[test]
    fn quoted_value_is_unquoted() {
        let y = SessionYaml::parse("WeekendInfo:\n TrackDisplayName: \"Spa\"\n").unwrap();
        assert_eq!(y.track_display_name, "Spa");
    }

    #[test]
    fn entry_without_its_number_is_skipped() {
        let yaml = "WeekendInfo:\n TrackDisplayName: X\nSplitTimeInfo:\n Sectors:\n - SectorStartPct: 0.5\n - SectorNum: 1\n   SectorStartPct: 0.6\n";
        let y = SessionYaml::parse(yaml).unwrap();
        assert_eq!(y.sectors.len(), 1);
        assert_eq!(y.sectors[0].sector_num, 1);
    }

    #[test]
    fn missing_weekend_info_fails() {
        assert!(SessionYaml::parse("SessionInfo:\n Sessions:\n").is_err());
        assert!(SessionYaml::parse("").is_err());
    }

    #[test]
    fn stray_lines_do_not_stop_parsing() {
        let yaml = "WeekendInfo:\n TrackDisplayName: X\n  over-indented line\n just text\nDriverInfo:\n DriverCarIdx: 7\n";
        let y = SessionYaml::parse(yaml).unwrap();
        assert_eq!(y.track_display_name, "X");
        assert_eq!(y.driver_car_idx, Some(7));
    }
}
