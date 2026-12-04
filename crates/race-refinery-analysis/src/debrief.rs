//! Session debrief: where a typical clean lap loses time to the session's best.
//!
//! Every lap is measured through the reference lap's corners and each corner
//! reports the median across laps, so one spin or one scruffy lap doesn't set
//! the story.

use serde::{Deserialize, Serialize};

use super::consistency::ConsistencyLap;
use super::corners::{
    brake_point, corner_windows, grid, likely_cause, min_in, throttle_point, CornerCause,
    CornerEvidence, CornerWindow, DeltaCurve, LapLanes, LapTimeline,
};

/// A lap this far off through one corner spun or left the track.
const OFF_SCALE_MS: f64 = 3000.0;

/// One corner of the reference lap. Every figure is the median over the laps
/// measured, minus the reference lap (positive time = slower than the reference).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebriefCorner {
    /// 1-based in track order; detected from speed, not the official turn number.
    pub number: u32,
    pub apex_pct: f64,
    /// Laps behind the medians.
    pub lap_count: usize,
    pub loss_ms: f64,
    /// Metres after the reference brake point (negative = braked earlier).
    pub brake_offset_m: Option<f64>,
    /// Metres after the reference full-throttle point (positive = later).
    pub throttle_offset_m: Option<f64>,
    /// Extra time with neither pedal pressed.
    pub coast_delta_ms: f64,
    /// m/s; negative = slower at the slowest point.
    pub min_speed_delta: Option<f64>,
    pub cause: Option<CornerCause>,
}

struct Sample {
    loss: f64,
    entry: f64,
    exit: f64,
    brake_m: Option<f64>,
    throttle_m: Option<f64>,
    coast: f64,
    min_speed: Option<f64>,
}

/// Measure `laps` against `reference`, worst corner first. Laps whose time
/// curve can't be built or doesn't overlap the reference are skipped.
pub fn debrief_corners(reference: &ConsistencyLap, laps: &[ConsistencyLap]) -> Vec<DebriefCorner> {
    let Some(ref_tl) = LapTimeline::from_trace(reference.traces, reference.lap_time_ms) else {
        return Vec::new();
    };
    let (start, end) = ref_tl.range();
    let grid = grid(start, end);
    let ref_lanes = LapLanes::new(reference.traces, &ref_tl, &grid);
    let track_length_m = ref_tl.track_length_m;

    let measured: Vec<(LapLanes, DeltaCurve)> = laps
        .iter()
        .filter(|lap| lap.lap_id != reference.lap_id)
        .filter_map(|lap| {
            let tl = LapTimeline::from_trace(lap.traces, lap.lap_time_ms)?;
            let lanes = LapLanes::new(lap.traces, &tl, &grid);
            Some((lanes, DeltaCurve::new(tl, ref_tl.clone())?))
        })
        .collect();

    let sample = |w: &CornerWindow, lanes: &LapLanes, delta: &DeltaCurve| -> Option<Sample> {
        let metres = |c: usize, r: usize| track_length_m.map(|l| (grid[c] - grid[r]) * l);
        let at_entry = delta.at_clamped(grid[w.entry])?;
        let at_apex = delta.at_clamped(grid[w.apex])?;
        let at_exit = delta.at_clamped(grid[w.exit])?;
        let loss = at_exit - at_entry;
        if loss.abs() > OFF_SCALE_MS {
            return None;
        }
        let brake = |l: &LapLanes| brake_point(&l.brake, w.brake_from, w.apex, w.prev_apex);
        let throttle = |l: &LapLanes| throttle_point(&l.speed, &l.throttle, w.entry, w.exit);
        let lifted = lanes.lifted(w.entry, w.exit) || ref_lanes.lifted(w.entry, w.exit);
        Some(Sample {
            loss,
            entry: at_apex - at_entry,
            exit: at_exit - at_apex,
            brake_m: brake(lanes)
                .zip(brake(&ref_lanes))
                .and_then(|(c, r)| metres(c, r)),
            throttle_m: if lifted {
                throttle(lanes)
                    .zip(throttle(&ref_lanes))
                    .and_then(|(c, r)| metres(c, r))
            } else {
                None
            },
            coast: lanes.technique(w).coast_ms - ref_lanes.technique(w).coast_ms,
            min_speed: min_in(&lanes.speed, w.entry, w.exit)
                .zip(min_in(&ref_lanes.speed, w.entry, w.exit))
                .map(|(c, r)| c - r),
        })
    };

    let mut corners: Vec<DebriefCorner> = corner_windows(&ref_lanes.speed)
        .iter()
        .filter_map(|w| {
            let samples: Vec<Sample> = measured
                .iter()
                .filter_map(|(lanes, delta)| sample(w, lanes, delta))
                .collect();
            let loss_ms = median(samples.iter().map(|s| s.loss))?;
            let coast_delta_ms = median(samples.iter().map(|s| s.coast))?;
            let brake_offset_m = median(samples.iter().filter_map(|s| s.brake_m));
            let throttle_offset_m = median(samples.iter().filter_map(|s| s.throttle_m));
            let min_speed_delta = median(samples.iter().filter_map(|s| s.min_speed));
            Some(DebriefCorner {
                number: w.number,
                apex_pct: grid[w.apex],
                lap_count: samples.len(),
                loss_ms,
                brake_offset_m,
                throttle_offset_m,
                coast_delta_ms,
                min_speed_delta,
                cause: likely_cause(&CornerEvidence {
                    time_delta_ms: loss_ms,
                    entry_delta_ms: median(samples.iter().map(|s| s.entry))?,
                    exit_delta_ms: median(samples.iter().map(|s| s.exit))?,
                    brake_m: brake_offset_m,
                    throttle_m: throttle_offset_m,
                    coast_delta_ms,
                    min_speed_delta,
                }),
            })
        })
        .collect();
    corners.sort_by(|a, b| b.loss_ms.total_cmp(&a.loss_ms));
    corners
}

fn median(values: impl Iterator<Item = f64>) -> Option<f64> {
    let mut values: Vec<f64> = values.collect();
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    Some(if values.len().is_multiple_of(2) {
        (values[mid - 1] + values[mid]) / 2.0
    } else {
        values[mid]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corners::tests::lap;
    use crate::types::TracePoint;

    fn input(lap_id: i64, traces: &[TracePoint]) -> ConsistencyLap<'_> {
        ConsistencyLap {
            lap_id,
            lap_time_ms: None,
            traces,
        }
    }

    /// Two-corner lap that only differs from the reference in its second corner.
    fn slow_second(apex_speed: f64) -> Vec<TracePoint> {
        let mut out = lap(&[0.25, 0.7], 30.0, 0.03, true);
        let second = lap(&[0.25, 0.7], apex_speed, 0.03, true);
        let mut elapsed = 0.0;
        for i in 0..out.len() {
            if out[i].dist_pct > 0.5 {
                out[i] = second[i].clone();
            }
            if i > 0 {
                let v = (out[i].speed + out[i - 1].speed) / 2.0;
                elapsed += (out[i].dist_pct - out[i - 1].dist_pct) * 5000.0 / v * 1000.0;
            }
            out[i].elapsed_ms = Some(elapsed);
        }
        out
    }

    #[test]
    fn worst_corner_comes_first_and_one_spin_does_not_count() {
        let reference = lap(&[0.25, 0.7], 30.0, 0.03, true);
        let typical = slow_second(26.0);
        let also = slow_second(26.0);
        let spin = slow_second(1.0);
        let laps = [
            input(1, &reference),
            input(2, &typical),
            input(3, &also),
            input(4, &spin),
        ];
        let corners = debrief_corners(&laps[0], &laps);
        assert_eq!(corners.len(), 2);
        assert_eq!(corners[0].number, 2);
        assert!(corners[0].loss_ms > 100.0, "{corners:?}");
        assert!(corners[0].min_speed_delta.unwrap() < -3.0);
        assert_eq!(corners[0].cause, Some(CornerCause::LowMinSpeed));
        assert!(corners[1].loss_ms.abs() < 20.0, "{corners:?}");
        assert_eq!(corners[1].cause, None);
        // The reference lap itself is never one of the samples.
        assert_eq!(corners[1].lap_count, 3);
        assert_eq!(corners[0].lap_count, 2);
    }

    #[test]
    fn needs_another_lap_to_compare() {
        let reference = lap(&[0.25], 30.0, 0.03, true);
        let only = [input(1, &reference)];
        assert!(debrief_corners(&only[0], &only).is_empty());
    }
}
