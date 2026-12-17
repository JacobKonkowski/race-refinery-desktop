use serde::{Deserialize, Serialize};

pub use race_refinery_telemetry::{RawFrame, SectorBoundary, SessionMeta};

/// A downsampled telemetry point kept for charts and comparison.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TracePoint {
    pub brake: Option<f32>,
    pub brake_raw: Option<f32>,
    pub clutch: Option<f32>,
    pub clutch_raw: Option<f32>,
    pub handbrake_raw: Option<f32>,
    pub push_to_pass: Option<bool>,
    pub steering_wheel_angle: Option<f32>,
    pub throttle: Option<f32>,
    pub throttle_raw: Option<f32>,
    
    pub brake_abs_active: Option<bool>,
    
    pub fuel_use_per_hour: Option<f32>,
    pub gear: Option<i32>,
    pub rpm: Option<f32>,
    pub speed: Option<f32>,

    pub lap_dist: Option<f32>,
    pub lap_dist_pct: Option<f32>,
    pub lat: Option<f32>,
    pub lon: Option<f32>,

    pub elapsed_ms: Option<f32>,
}

/// Frames grouped into a single lap, with the SDK values sampled at the
/// transition into the following lap.
#[derive(Debug, Clone)]
pub struct LapFrames {
    pub frames: Vec<RawFrame>,
}

/// A fully analyzed lap: SDK facts + computed products. No `valid`/`lap_kind`.
#[derive(Debug, Clone)]
pub struct AnalyzedLap {
    pub session_num: i32,
    pub session_type: String,
    pub lap_number: i8,
    pub lap_time_ms: Option<f64>,
    pub delta_best_ok: Option<bool>,
    pub delta_session_best_ok: Option<bool>,
    pub on_pit_road_start: bool,
    pub on_pit_road_end: bool,
    pub lap_dist_pct_min: Option<f32>,
    pub lap_dist_pct_max: Option<f32>,
    pub fuel_start: Option<f64>,
    pub fuel_used: Option<f64>,
    pub avg_speed: Option<f64>,
    pub lf_temp: Option<f64>,
    pub rf_temp: Option<f64>,
    pub lr_temp: Option<f64>,
    pub rr_temp: Option<f64>,
    pub lf_pressure: Option<f64>,
    pub rf_pressure: Option<f64>,
    pub lr_pressure: Option<f64>,
    pub rr_pressure: Option<f64>,
    pub sectors: Vec<(i32, f64)>,
    pub traces: Vec<TracePoint>,
}

impl AnalyzedLap {
    /// Whether this lap counts for the session best / default compare reference.
    ///
    /// Requires an official time, both sim `_OK` flags, and near-full distance
    /// coverage so incomplete/reset fragments never become the "best" lap.
    pub fn pace_eligible(&self) -> bool {
        super::cleanup::pace_eligible_from(
            self.lap_time_ms,
            self.delta_best_ok,
            self.delta_session_best_ok,
            self.lap_dist_pct_max.unwrap(),
        )
    }
}

/// Result of analyzing a whole IBT file.
#[derive(Debug, Clone)]
pub struct AnalyzedSession {
    pub track: String,
    pub car: String,
    pub session_date: String,
    pub laps: Vec<AnalyzedLap>,
    /// Circuit outline generated from this session's GPS samples, when the
    /// source carried `Lat` / `Lon` and one lap covered the track.
    pub track_map: Option<super::track_map::TrackOutline>,
}

impl AnalyzedSession {
    /// Fastest pace-eligible lap time across all sub-sessions, if any.
    pub fn best_lap_ms(&self) -> Option<f64> {
        self.laps
            .iter()
            .filter(|l| l.pace_eligible())
            .filter_map(|l| l.lap_time_ms)
            .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
    }
}