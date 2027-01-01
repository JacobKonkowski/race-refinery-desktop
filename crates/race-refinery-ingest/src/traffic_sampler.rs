//! Sparse CarIdx proximity sampling during IBT import (not stored on every frame).

use crate::ibt_importer_raw::{RawIbt, Value, VarHeader};
use race_refinery_analysis::{field_nearby, TrafficSample};

/// Sample every N frames (~0.5 s at 60 Hz) so CarIdx arrays stay cheap.
const SAMPLE_EVERY: usize = 30;

pub struct TrafficSampler {
    player_idx: Option<VarHeader>,
    lap: Option<VarHeader>,
    session_num: Option<VarHeader>,
    lap_dist_pct: Option<VarHeader>,
    car_idx_lap_dist: Option<VarHeader>,
    car_idx_on_pit: Option<VarHeader>,
    frame_i: usize,
    samples: Vec<TrafficSample>,
}

impl TrafficSampler {
    pub fn from_ibt(ibt: &RawIbt) -> Self {
        Self {
            player_idx: ibt.var("PlayerCarIdx").cloned(),
            lap: ibt.var("Lap").cloned(),
            session_num: ibt.var("SessionNum").cloned(),
            lap_dist_pct: ibt.var("LapDistPct").cloned(),
            car_idx_lap_dist: ibt.var("CarIdxLapDistPct").cloned(),
            car_idx_on_pit: ibt.var("CarIdxOnPitRoad").cloned(),
            frame_i: 0,
            samples: Vec::new(),
        }
    }

    pub fn available(&self) -> bool {
        self.player_idx.is_some() && self.car_idx_lap_dist.is_some() && self.lap.is_some()
    }

    pub fn observe(&mut self, data: &[u8]) {
        self.frame_i += 1;
        if !self.available() || self.frame_i % SAMPLE_EVERY != 1 {
            return;
        }
        let Some(player_info) = &self.player_idx else {
            return;
        };
        let Some(dist_info) = &self.car_idx_lap_dist else {
            return;
        };
        let Some(lap_info) = &self.lap else {
            return;
        };
        let player_idx = player_info.i32(data).unwrap_or(-1);
        if player_idx < 0 {
            return;
        }
        let Some(field_pct) = read_array(data, dist_info, |v| Some(v.as_f64() as f32)) else {
            return;
        };
        let on_pit = self
            .car_idx_on_pit
            .as_ref()
            .and_then(|v| read_array(data, v, Value::as_bool))
            .unwrap_or_else(|| vec![false; field_pct.len()]);
        let player_pct = field_pct
            .get(player_idx as usize)
            .copied()
            .or_else(|| self.lap_dist_pct.as_ref().and_then(|v| v.f32(data)))
            .unwrap_or(-1.0);
        let nearby = field_nearby(player_idx, player_pct, &field_pct, &on_pit);
        if !nearby {
            return;
        }
        self.samples.push(TrafficSample {
            session_num: self
                .session_num
                .as_ref()
                .and_then(|v| v.i32(data))
                .unwrap_or(0),
            lap: lap_info.i32(data).unwrap_or(0),
            dist_pct: player_pct.clamp(0.0, 0.999),
            nearby: true,
        });
    }

    pub fn into_samples(self) -> Vec<TrafficSample> {
        self.samples
    }
}

/// Every element of a per-car array, converted with `convert`. `None` when any
/// element is missing or cannot be converted, so a mistyped array is skipped
/// rather than read as zeros.
fn read_array<T>(
    data: &[u8],
    var: &VarHeader,
    convert: impl Fn(Value) -> Option<T>,
) -> Option<Vec<T>> {
    (0..var.count)
        .map(|i| var.value_at(data, i).and_then(&convert))
        .collect()
}
