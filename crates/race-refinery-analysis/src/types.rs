use serde::{Deserialize, Serialize};

pub use race_refinery_telemetry::{RawFrame, SectorBoundary, SessionMeta};

/// A downsampled telemetry point kept for charts and comparison.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TracePoint {
    pub brake: Option<f32>,
    pub brake_raw: Option<f32>,
    pub clutch: Option<f32>,
    pub handbrake: Option<f32>,
    pub handbrake_raw: Option<f32>,
    pub push_to_pass: Option<bool>,
    pub steering_wheel_angle: Option<f32>,
    pub throttle: Option<f32>,
    pub throttle_raw: Option<f32>,
    
    pub brake_abs_active: Option<bool>,
    pub brake_abs_cut_pct: Option<f32>,
    pub energy_battery_to_mgu_k_lap: Option<i8>,
    
    pub fuel_level: Option<f32>,
    pub fuel_use_per_hour: Option<f32>,
    pub gear: Option<i8>,
    pub rpm: Option<f32>,
    pub speed: Option<f32>,
    pub lf_speed: Option<f32>,
    pub lf_pressure: Option<f32>,
    pub lf_temp_l: Option<f32>,
    pub lf_temp_m: Option<f32>,
    pub lf_temp_r: Option<f32>,
    pub lr_speed: Option<f32>,
    pub lr_pressure: Option<f32>,
    pub lr_temp_l: Option<f32>,
    pub lr_temp_m: Option<f32>,
    pub lr_temp_r: Option<f32>,
    pub rf_speed: Option<f32>,
    pub rf_pressure: Option<f32>,
    pub rf_temp_l: Option<f32>,
    pub rf_temp_m: Option<f32>,
    pub rf_temp_r: Option<f32>,
    pub rr_speed: Option<f32>,
    pub rr_pressure: Option<f32>,
    pub rr_temp_l: Option<f32>,
    pub rr_temp_m: Option<f32>,
    pub rr_temp_r: Option<f32>,
    pub velocity_x: Option<f32>,
    pub velocity_y: Option<f32>,
    pub velocity_z: Option<f32>,
    pub vert_accel: Option<f32>,
    pub yaw: Option<f32>,
    pub yaw_rate: Option<f32>,
    
    pub lat_accel: Option<f32>,
    pub long_accel: Option<f32>,
    pub pitch: Option<f32>,
    pub pitch_rate: Option<f32>,
    pub player_track_surface: Option<i8>,
    pub player_track_surface_material: Option<i8>,
    pub roll: Option<f32>,
    pub roll_rate: Option<f32>,
}

/// Frames grouped into a single lap, with the SDK values sampled at the
/// transition into the following lap.
#[derive(Debug, Clone)]
pub struct LapFrames {
    pub air_density: f32,
    pub air_pressure: f32,
    pub air_temp: f32,
    pub alt: f32,
    pub fog_leve: f32,
    pub precipitation: f32,
    pub skies: i8,
    pub solar_altitude: f32,
    pub solar_azimuth: f32,
    pub track_temp_crew: i8,
    pub track_wetness: i8,
    pub weather_declared_wet: bool,
    pub wind_dir: f32,
    pub wind_vel: f32,

    pub frames: Vec<RawFrame>,
}

/// A fully analyzed lap: SDK facts + computed products. No `valid`/`lap_kind`.
#[derive(Debug, Clone)]
pub struct AnalyzedLap {
    pub session_num: i16,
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