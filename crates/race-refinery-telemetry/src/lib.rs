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
    pub air_density: f32,
    pub air_pressure: f32,
    pub air_temp: f32,
    pub alt: f32,
    pub fog_level: f32,
    pub precipitation: f32,
    pub skies: i8,
    pub solar_altitude: f32,
    pub solar_azimuth: f32,
    pub track_temp_crew: i8,
    pub track_wetness: i8,
    pub weather_declared_wet: bool,
    pub wind_dir: f32,
    pub wind_vel: f32,

    pub brake: f32,
    pub brake_raw: f32,
    pub clutch: f32,
    pub hand_brake: f32,
    pub hand_brake_raw: f32,
    pub push_to_pass: bool,
    pub steering_wheel_angle: f32,
    pub throttle: f32,
    pub throttle_raw: f32,

    pub brake_abs_active: bool,
    pub brake_abs_cut_pct: f32,
    pub energy_battery_to_mgu_klap: i8,
    pub energy_ers_battery: i8,
    pub energy_ers_battery_pct: f32,
    pub energy_mgu_k_lap_deploy_pct: f32,
    pub engine_warnings: i8, // bitfield

    pub fast_repair_available: i8,
    pub fast_repair_used: i8,
    pub left_tire_sets_available: i8,
    pub left_tire_sets_used: i8,
    pub p2p_count: f32,
    pub pits_open: bool,
    pub pitstop_active: bool,
    pub pit_sv_flags: i8, // bitfield
    pub pit_sv_fuel: f32,
    pub pit_sv_lf_p: f32,
    pub pit_sv_lr_p: f32,
    pub pit_sv_rf_p: f32,
    pub pit_sv_rr_p: f32,
    pub pit_sv_tire_compound: i8,
    pub rear_tire_sets_available: i8,
    pub rear_tire_sets_used: i8,
    pub tire_sets_available: i8,
    pub tire_sets_used: i8,

    pub fuel_level: f32,
    pub fuel_level_pct: f32,
    pub fuel_press: f32,
    pub fuel_use_per_hour: f32,
    pub gear: i8,
    pub lap: i8,
    pub lap_best_lap: f32,
    pub lap_best_lap_time: i8,
    pub oil_level: f32,
    pub oil_press: f32,
    pub oil_temp: f32,
    pub on_pit_road: bool,
    pub p2p_status: bool,
    pub player_tire_compound: i8,
    pub rpm: f32,
    pub speed: f32,
    pub lf_speed: f32,
    pub lf_pressure: f32,
    pub lf_cold_pressure: f32,
    pub lf_temp_l: f32,
    pub lf_temp_m: f32,
    pub lf_temp_r: f32,
    pub lf_wear_l: f32,
    pub lf_wear_m: f32,
    pub lf_wear_r: f32,
    pub lr_speed: f32,
    pub lr_pressure: f32,
    pub lr_cold_pressure: f32,
    pub lr_temp_l: f32,
    pub lr_temp_m: f32,
    pub lr_temp_r: f32,
    pub lr_wear_l: f32,
    pub lr_wear_m: f32,
    pub lr_wear_r: f32,
    pub rf_speed: f32,
    pub rf_pressure: f32,
    pub rf_cold_pressure: f32,
    pub rf_temp_l: f32,
    pub rf_temp_m: f32,
    pub rf_temp_r: f32,
    pub rf_wear_l: f32,
    pub rf_wear_m: f32,
    pub rf_wear_r: f32,
    pub rr_speed: f32,
    pub rr_pressure: f32,
    pub rr_cold_pressure: f32,
    pub rr_temp_l: f32,
    pub rr_temp_m: f32,
    pub rr_temp_r: f32,
    pub rr_wear_l: f32,
    pub rr_wear_m: f32,
    pub rr_wear_r: f32,
    pub tire_lf_rumble_pitch: i8,
    pub tire_lr_rumble_pitch: i8,
    pub tire_rf_rumble_pitch: i8,
    pub tire_rr_rumble_pitch: i8,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub velocity_z: f32,
    pub vert_accel: f32,
    pub voltage: f32,
    pub water_level: f32,
    pub water_temp: f32,
    pub yaw: f32,
    pub yaw_north: f32,
    pub yaw_rate: f32,

    pub car_left_right: i8, // enum
    pub lat_accel: f32,
    pub long_accel: f32,
    pub pitch: f32,
    pub pitch_rate: f32,
    pub player_car_class_position: i8,
    pub player_car_idx: i8,
    pub player_car_in_pit_stall: bool,
    pub player_car_position: i8,
    pub player_track_surface: i8,
    pub player_track_surface_material: i8,
    pub roll: f32,
    pub roll_rate: f32,

    pub display_units: i8,
    pub session_flags: i8, // bitfield
    pub session_laps_remain_ex: i8,
    pub session_laps_total: i8,
    pub session_state: i8, // bitfield
    pub session_time_remain: i8,
    pub session_time_total: f32,
    pub steering_wheel_angle_max: f32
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
