//! Shared telemetry domain types.
//!
//! These mirror iRacing SDK channels one-to-one. They contain **no** invented
//! taxonomy (no "lap kind", no heuristic "validity"): only raw samples plus the
//! `_OK` flags the sim itself publishes. Both IBT ingest and any future live
//! source produce these same types, so the analysis layer never needs to know
//! where the frames came from.
//!
//! This module performs no I/O and has no Tauri dependency.

/// One telemetry sample. Field names map directly to iRacing SDK channels.
#[derive(Debug, Clone, Default)]
pub struct RawFrame {
    pub brake: f32,
    pub steering_wheel_angle: f32,
    pub throttle: f32,
    pub fuel_level: f32,
    pub gear: i32,
    pub lap: i32,
    pub lap_best_lap: i32,
    pub lap_best_lap_time: f32,
    pub rpm: f32,
    pub speed: f32,
    pub lap_dist: f32,
    pub lat: f32,
    pub lon: f32,
    pub session_time: f32,
    pub lap_dist_pct: f32,
    pub session_number: i8,
    pub on_pit_road: bool,
    pub lap_last_lap_time: f32,
    pub lap_delta_to_best_lap_ok: f32,

    pub air_density: Option<f32>,
    pub air_pressure: Option<f32>,
    pub air_temp: Option<f32>,
    pub alt: Option<f32>,
    pub fog_level: Option<f32>,
    pub precipitation: Option<f32>,
    pub skies: Option<i8>,
    pub solar_altitude: Option<f32>,
    pub solar_azimuth: Option<f32>,
    pub track_temp_crew: Option<i8>,
    pub track_wetness: Option<i8>,
    pub weather_declared_wet: Option<bool>,
    pub wind_dir: Option<f32>,
    pub wind_vel: Option<f32>,

    pub brake_raw: Option<f32>,
    pub clutch: Option<f32>,
    pub clutch_raw: Option<f32>,
    pub handbrake_raw: Option<f32>,
    pub push_to_pass: Option<bool>,
    pub throttle_raw: Option<f32>,

    pub brake_abs_active: Option<bool>,
    pub brake_abs_cut_pct: Option<f32>,
    pub dc_abs: Option<f32>,
    pub engine_warnings: Option<i8>, // bitfield
    pub shift_indicator_pct: Option<f32>,
    pub shift_power_pct: Option<f32>,
    pub shifter: Option<f32>,

    pub pit_opt_repair_left: Option<i8>,
    pub pit_repair_left: Option<i8>,
    pub fast_repair_available: Option<i8>,
    pub fast_repair_used: Option<i8>,
    pub left_tire_sets_available: Option<i8>,
    pub left_tire_sets_used: Option<i8>,
    pub right_tire_sets_available: Option<i8>,
    pub right_tire_sets_used: Option<i8>,
    pub front_tire_sets_available: Option<i8>,
    pub front_tire_sets_used: Option<i8>,
    pub rear_tire_sets_available: Option<i8>,
    pub rear_tire_sets_used: Option<i8>,
    pub tire_sets_available: Option<i8>,
    pub tire_sets_used: Option<i8>,
    pub player_car_dry_tire_set_limit: Option<i8>,
    pub p2p_count: Option<f32>,
    pub pits_open: Option<bool>,
    pub pitstop_active: Option<bool>,
    pub pit_sv_flags: Option<i8>, // bitfield
    pub pit_sv_fuel: Option<f32>,
    pub pit_sv_lf_p: Option<f32>,
    pub pit_sv_lr_p: Option<f32>,
    pub pit_sv_rf_p: Option<f32>,
    pub pit_sv_rr_p: Option<f32>,
    pub pit_sv_tire_compound: Option<i8>,

    pub fuel_level_pct: Option<f32>,
    pub fuel_press: Option<f32>,
    pub fuel_use_per_hour: Option<f32>,
    pub oil_level: Option<f32>,
    pub oil_press: Option<f32>,
    pub oil_temp: Option<f32>,
    pub p2p_status: Option<bool>,
    pub player_tire_compound: Option<i8>,
    pub engine0_rpm: Option<f32>,
    pub lf_speed: Option<f32>,
    pub lf_pressure: Option<f32>,
    pub lf_cold_pressure: Option<f32>,
    pub lf_temp_l: Option<f32>,
    pub lf_temp_m: Option<f32>,
    pub lf_temp_r: Option<f32>,
    pub lf_wear_l: Option<f32>,
    pub lf_wear_m: Option<f32>,
    pub lf_wear_r: Option<f32>,
    pub lr_speed: Option<f32>,
    pub lr_pressure: Option<f32>,
    pub lr_cold_pressure: Option<f32>,
    pub lr_temp_l: Option<f32>,
    pub lr_temp_m: Option<f32>,
    pub lr_temp_r: Option<f32>,
    pub lr_wear_l: Option<f32>,
    pub lr_wear_m: Option<f32>,
    pub lr_wear_r: Option<f32>,
    pub rf_speed: Option<f32>,
    pub rf_pressure: Option<f32>,
    pub rf_cold_pressure: Option<f32>,
    pub rf_temp_l: Option<f32>,
    pub rf_temp_m: Option<f32>,
    pub rf_temp_r: Option<f32>,
    pub rf_wear_l: Option<f32>,
    pub rf_wear_m: Option<f32>,
    pub rf_wear_r: Option<f32>,
    pub rr_speed: Option<f32>,
    pub rr_pressure: Option<f32>,
    pub rr_cold_pressure: Option<f32>,
    pub rr_temp_l: Option<f32>,
    pub rr_temp_m: Option<f32>,
    pub rr_temp_r: Option<f32>,
    pub rr_wear_l: Option<f32>,
    pub rr_wear_m: Option<f32>,
    pub rr_wear_r: Option<f32>,
    pub tire_lf_rumble_pitch: Option<i8>,
    pub tire_lr_rumble_pitch: Option<i8>,
    pub tire_rf_rumble_pitch: Option<i8>,
    pub tire_rr_rumble_pitch: Option<i8>,
    pub lat_accel: Option<f32>,
    pub long_accel: Option<f32>,
    pub velocity_x: Option<f32>,
    pub velocity_y: Option<f32>,
    pub velocity_z: Option<f32>,
    pub vert_accel: Option<f32>,
    pub voltage: Option<f32>,
    pub water_level: Option<f32>,
    pub water_temp: Option<f32>,
    pub yaw: Option<f32>,
    pub yaw_north: Option<f32>,
    pub yaw_rate: Option<f32>,

    pub is_on_track: Option<i8>,
    pub is_on_track_car: Option<i8>,
    pub car_dist_ahead: Option<f32>,
    pub car_dist_behind: Option<f32>,
    pub pitch: Option<f32>,
    pub pitch_rate: Option<f32>,
    pub roll: Option<f32>,
    pub roll_rate: Option<f32>,
    pub player_car_class_position: Option<i8>,
    pub player_car_idx: Option<i8>,
    pub player_car_in_pit_stall: Option<bool>,
    pub player_car_position: Option<i8>,
    pub player_track_surface: Option<i8>,
    pub player_track_surface_material: Option<i8>,

    pub driver_marker: Option<i8>,

    pub track_temp: Option<f32>,
    pub relative_humidity: Option<f32>,

    pub session_num: Option<f32>,
    pub session_flags: Option<i8>, // bitfield
    pub session_laps_remain_ex: Option<i8>,
    pub session_laps_total: Option<i8>,
    pub session_state: Option<i8>, // bitfield
    pub session_time_remain: Option<i8>,
    pub session_time_total: Option<f32>,
    pub session_time_of_day: Option<f32>,
    pub steering_wheel_angle_max: Option<f32>,
    pub player_incidents: Option<i8>,
}

/// A sector split line from the session YAML `SplitTimeInfo.Sectors[]`.
/// `start_pct` is where the region *begins* (sector 0 sits at 0%).
#[derive(Debug, Clone, PartialEq)]
pub struct SectorBoundary {
    pub sector_num: i8,
    pub start_pct: f64,
}

/// Session-level metadata resolved from the IBT session YAML.
#[derive(Debug, Clone, Default)]
pub struct SessionMeta {
    pub track: String,
    pub car: String,
    pub session_date: String,
    pub sector_boundaries: Vec<SectorBoundary>,
    /// Map of `SessionNum` -> human label (e.g. "Practice", "Race").
    pub session_labels: std::collections::HashMap<i32, String>,
}

/// Track identity used as a key for sessions, outlines and lap comparisons.
///
/// iRacing shares `TrackDisplayName` across layouts, so the configuration name is
/// appended when the sim provides one (e.g. `Daytona International Speedway - Oval`).
pub fn track_identity(display_name: &str, config_name: Option<&str>) -> String {
    let name = display_name.trim();
    match config_name.map(str::trim).filter(|c| !c.is_empty()) {
        Some(config) if name.is_empty() => config.to_string(),
        Some(config) => format!("{name} - {config}"),
        None => name.to_string(),
    }
}

#[cfg(test)]
mod track_identity_tests {
    use super::track_identity;

    #[test]
    fn layouts_of_one_track_stay_distinct() {
        assert_eq!(track_identity("Daytona", Some("Oval")), "Daytona - Oval");
        assert_eq!(
            track_identity("Daytona", Some("Road Course")),
            "Daytona - Road Course"
        );
    }

    #[test]
    fn single_layout_tracks_keep_their_name() {
        assert_eq!(track_identity("Spa", None), "Spa");
        assert_eq!(track_identity("Spa", Some("  ")), "Spa");
    }
}
