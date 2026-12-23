//! Pre-resolved variable offsets for fast per-frame extraction (no allocation).

use anyhow::{Context, Result};

use race_refinery_analysis::RawFrame;

use crate::ibt_importer_raw::{RawIbt, VarHeader};

pub struct FastFrameExtractor {
    session_num: Option<VarHeader>,
    lap: VarHeader,
    lap_dist_pct: VarHeader,
    speed: VarHeader,
    throttle: VarHeader,
    brake: VarHeader,
    steering: VarHeader,
    gear: VarHeader,
    fuel_level: VarHeader,
    on_pit_road: VarHeader,
    session_time: VarHeader,
    // Optional: present in modern IBT files, absent in older ones.
    lap_last_lap_time: Option<VarHeader>,
    delta_best_ok: Option<VarHeader>,
    delta_session_best_ok: Option<VarHeader>,
    lat: Option<VarHeader>,
    lon: Option<VarHeader>,
    throttle_raw: Option<VarHeader>,
    brake_raw: Option<VarHeader>,
    clutch: Option<VarHeader>,
    clutch_raw: Option<VarHeader>,
    handbrake_raw: Option<VarHeader>,
    abs_active: Option<VarHeader>,
    rpm: Option<VarHeader>,
    lat_accel: Option<VarHeader>,
    long_accel: Option<VarHeader>,
    yaw_rate: Option<VarHeader>,
    lf_temp: Option<VarHeader>,
    rf_temp: Option<VarHeader>,
    lr_temp: Option<VarHeader>,
    rr_temp: Option<VarHeader>,
    lf_pressure: Option<VarHeader>,
    rf_pressure: Option<VarHeader>,
    lr_pressure: Option<VarHeader>,
    rr_pressure: Option<VarHeader>,
}

impl FastFrameExtractor {
    pub fn from_ibt(ibt: &RawIbt) -> Result<Self> {
        fn req(ibt: &RawIbt, name: &str) -> Result<VarHeader> {
            ibt.var(name)
                .cloned()
                .with_context(|| format!("telemetry variable '{name}' not found in IBT"))
        }

        fn tire_temp(ibt: &RawIbt, mid: &str, carcass: &str) -> Option<VarHeader> {
            ibt.var(mid).or_else(|| ibt.var(carcass)).cloned()
        }

        fn tire_pressure(ibt: &RawIbt, cold: &str, hot: &str) -> Option<VarHeader> {
            ibt.var(cold).or_else(|| ibt.var(hot)).cloned()
        }

        Ok(Self {
            session_num: ibt.var("SessionNum").cloned(),
            lap: req(ibt, "Lap")?,
            lap_dist_pct: req(ibt, "LapDistPct")?,
            speed: req(ibt, "Speed")?,
            throttle: req(ibt, "Throttle")?,
            brake: req(ibt, "Brake")?,
            steering: req(ibt, "SteeringWheelAngle")?,
            gear: req(ibt, "Gear")?,
            fuel_level: req(ibt, "FuelLevel")?,
            on_pit_road: req(ibt, "OnPitRoad")?,
            session_time: req(ibt, "SessionTime")?,
            lap_last_lap_time: ibt.var("LapLastLapTime").cloned(),
            delta_best_ok: ibt.var("LapDeltaToBestLap_OK").cloned(),
            delta_session_best_ok: ibt.var("LapDeltaToSessionBestLap_OK").cloned(),
            lat: ibt.var("Lat").cloned(),
            lon: ibt.var("Lon").cloned(),
            throttle_raw: ibt.var("ThrottleRaw").cloned(),
            brake_raw: ibt.var("BrakeRaw").cloned(),
            clutch: ibt.var("Clutch").cloned(),
            clutch_raw: ibt.var("ClutchRaw").cloned(),
            handbrake_raw: ibt.var("HandbrakeRaw").cloned(),
            abs_active: ibt.var("BrakeABSactive").cloned(),
            rpm: ibt.var("RPM").cloned(),
            lat_accel: ibt.var("LatAccel").cloned(),
            long_accel: ibt.var("LongAccel").cloned(),
            yaw_rate: ibt.var("YawRate").cloned(),
            lf_temp: tire_temp(ibt, "LFtempM", "LFtempCM"),
            rf_temp: tire_temp(ibt, "RFtempM", "RFtempCM"),
            lr_temp: tire_temp(ibt, "LRtempM", "LRtempCM"),
            rr_temp: tire_temp(ibt, "RRtempM", "RRtempCM"),
            // Cold preferred, then hot / carcass-style fallbacks used by some cars.
            lf_pressure: tire_pressure(ibt, "LFcoldPressure", "LFpressure"),
            rf_pressure: tire_pressure(ibt, "RFcoldPressure", "RFpressure"),
            lr_pressure: tire_pressure(ibt, "LRcoldPressure", "LRpressure"),
            rr_pressure: tire_pressure(ibt, "RRcoldPressure", "RRpressure"),
        })
    }

    #[inline]
    pub fn extract(&self, data: &[u8]) -> RawFrame {
        RawFrame {
            session_num: self
                .session_num
                .as_ref()
                .map(|v| read_i32(data, v))
                .unwrap_or(0),
            lap: read_i32(data, &self.lap),
            lap_dist_pct: read_f32(data, &self.lap_dist_pct),
            speed: read_f32(data, &self.speed),
            throttle: read_f32(data, &self.throttle),
            brake: read_f32(data, &self.brake),
            throttle_raw: self.throttle_raw.as_ref().map(|v| read_f32(data, v)),
            brake_raw: self.brake_raw.as_ref().map(|v| read_f32(data, v)),
            clutch: self.clutch.as_ref().map(|v| read_f32(data, v)),
            clutch_raw: self.clutch_raw.as_ref().map(|v| read_f32(data, v)),
            handbrake_raw: self.handbrake_raw.as_ref().map(|v| read_f32(data, v)),
            abs_active: self.abs_active.as_ref().map(|v| read_bool(data, v)),
            steering: read_f32(data, &self.steering),
            gear: read_i32(data, &self.gear),
            rpm: self.rpm.as_ref().map(|v| read_f32(data, v)),
            lat_accel: self.lat_accel.as_ref().map(|v| read_f32(data, v)),
            long_accel: self.long_accel.as_ref().map(|v| read_f32(data, v)),
            yaw_rate: self.yaw_rate.as_ref().map(|v| read_f32(data, v)),
            fuel_level: read_f32(data, &self.fuel_level),
            on_pit_road: read_bool(data, &self.on_pit_road),
            session_time: read_f64(data, &self.session_time),
            lap_last_lap_time: self.lap_last_lap_time.as_ref().map(|v| read_f32(data, v)),
            delta_best_ok: self.delta_best_ok.as_ref().map(|v| read_bool(data, v)),
            delta_session_best_ok: self
                .delta_session_best_ok
                .as_ref()
                .map(|v| read_bool(data, v)),
            lat: self.lat.as_ref().map(|v| read_f64(data, v)),
            lon: self.lon.as_ref().map(|v| read_f64(data, v)),
            lf_temp: self
                .lf_temp
                .as_ref()
                .map(|v| read_f32(data, v))
                .unwrap_or(0.0),
            rf_temp: self
                .rf_temp
                .as_ref()
                .map(|v| read_f32(data, v))
                .unwrap_or(0.0),
            lr_temp: self
                .lr_temp
                .as_ref()
                .map(|v| read_f32(data, v))
                .unwrap_or(0.0),
            rr_temp: self
                .rr_temp
                .as_ref()
                .map(|v| read_f32(data, v))
                .unwrap_or(0.0),
            lf_pressure: self.lf_pressure.as_ref().map(|v| read_f32(data, v)),
            rf_pressure: self.rf_pressure.as_ref().map(|v| read_f32(data, v)),
            lr_pressure: self.lr_pressure.as_ref().map(|v| read_f32(data, v)),
            rr_pressure: self.rr_pressure.as_ref().map(|v| read_f32(data, v)),
        }
    }
}

// Each value is decoded by the type its header declares, then converted to the
// number wanted. Only a value that cannot be that number (a float asked for as
// an integer or flag) falls back to 0 / false.

#[inline]
fn read_f32(data: &[u8], info: &VarHeader) -> f32 {
    info.f32(data).unwrap_or(0.0)
}

#[inline]
fn read_f64(data: &[u8], info: &VarHeader) -> f64 {
    info.f64(data).unwrap_or(0.0)
}

#[inline]
fn read_i32(data: &[u8], info: &VarHeader) -> i32 {
    info.i32(data).unwrap_or(0)
}

#[inline]
fn read_bool(data: &[u8], info: &VarHeader) -> bool {
    info.bool(data).unwrap_or(false)
}
