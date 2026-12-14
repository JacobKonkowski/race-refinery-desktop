use pitwall::SessionInfo;
use tracing::debug;

use race_refinery_telemetry::SectorBoundary;

/// Minimum sector duration; matches live audio coach filter.
pub const MIN_SECTOR_MS: f64 = 1000.0;

const SF_WRAP_PREV_MIN: f32 = 0.9;
const SF_WRAP_CURR_MAX: f32 = 0.1;
const PCT_REGRESSION_EPS: f32 = 0.05;
/// A forward jump this large, faster than any car covers it, is a tow or reset.
const TELEPORT_MIN_PCT: f32 = 0.05;
const TELEPORT_PCT_PER_S: f64 = 0.4;
/// Ignore finish-line markers at or near 100%.
const FINISH_MAX_PCT: f64 = 0.999;
const PCT_DEDUPE_EPS: f64 = 0.001;
/// Past this, a wrap stored by `advance` belongs to an earlier pass of the line.
const LINE_CROSSING_STALE_PCT: f32 = 0.5;
/// Extrapolate to the line only when it is at most this many frames' travel ahead.
const LINE_EXTRAPOLATE_MAX_FRAMES: f32 = 2.0;

/// Whether `LapDistPct` passed start/finish between two frames.
pub fn is_line_wrap(prev_pct: f32, curr_pct: f32) -> bool {
    prev_pct > SF_WRAP_PREV_MIN && curr_pct < SF_WRAP_CURR_MAX
}

/// When the car passed start/finish between two frames either side of it,
/// interpolated on lap distance the same way as a sector boundary.
pub fn interpolate_line_crossing(
    prev_pct: f32,
    prev_time: f64,
    curr_pct: f32,
    curr_time: f64,
) -> f64 {
    let before = 1.0 - f64::from(prev_pct);
    let after = f64::from(curr_pct);
    let ratio = if before + after > f64::EPSILON {
        (before / (before + after)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    prev_time + (curr_time - prev_time) * ratio
}

/// When the car will reach start/finish, extended from two frames short of
/// it at their speed. `None` when the car is not moving towards the line or
/// the line is more than a couple of frames away.
pub fn extrapolate_line_crossing(
    prev_pct: f32,
    prev_time: f64,
    curr_pct: f32,
    curr_time: f64,
) -> Option<f64> {
    let step = curr_pct - prev_pct;
    let remaining = 1.0 - curr_pct;
    if step <= f32::EPSILON || remaining < 0.0 || remaining > step * LINE_EXTRAPOLATE_MAX_FRAMES {
        return None;
    }
    Some(curr_time + (curr_time - prev_time) * f64::from(remaining) / f64::from(step))
}

/// Sorted region start positions (includes 0% when sector data exists).
///
/// iRacing `SplitTimeInfo.Sectors[].SectorStartPct` marks where each sector
/// **begins**. Sector 0 at 0% is the start of the first timed region.
pub fn region_starts(boundaries: &[SectorBoundary]) -> Vec<f64> {
    let mut starts: Vec<f64> = boundaries
        .iter()
        .map(|b| b.start_pct)
        .filter(|&pct| pct < FINISH_MAX_PCT)
        .collect();

    if starts.is_empty() {
        return Vec::new();
    }

    starts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    starts.dedup_by(|a, b| (*a - *b).abs() < PCT_DEDUPE_EPS);

    if starts[0] > PCT_DEDUPE_EPS {
        starts.insert(0, 0.0);
    }

    starts
}

/// Split lines used for crossing detection: region starts after 0% (interior boundaries).
pub fn normalize_sector_boundaries(boundaries: &[SectorBoundary]) -> Vec<SectorBoundary> {
    let regions = region_starts(boundaries);
    if regions.len() < 2 {
        return Vec::new();
    }

    regions
        .iter()
        .skip(1)
        .enumerate()
        .map(|(idx, &start_pct)| SectorBoundary {
            sector_num: (idx + 1) as i32,
            start_pct,
        })
        .collect()
}

/// Number of timed sectors (S1..SN) for the track layout.
pub fn sector_count(boundaries: &[SectorBoundary]) -> usize {
    region_starts(boundaries).len()
}

/// Region start pcts plus implicit finish at 1.0 ΓÇö for UI progress bars.
pub fn display_sector_boundaries(boundaries: &[SectorBoundary]) -> Vec<f64> {
    let mut display = region_starts(boundaries);
    if display.is_empty() {
        return display;
    }
    if *display.last().unwrap_or(&0.0) < 1.0 - PCT_DEDUPE_EPS {
        display.push(1.0);
    }
    display
}

/// SDK-style current sector: max region index where `pct > start`, 1-indexed for display.
pub fn current_sector_from_pct(pct: f32, boundaries: &[SectorBoundary]) -> i32 {
    let regions = region_starts(boundaries);
    if regions.is_empty() {
        return 1;
    }
    let pct = pct as f64;
    let idx = regions.iter().rposition(|&start| pct > start).unwrap_or(0);
    (idx + 1) as i32
}

/// Read sector split lines from session YAML (shared by live telemetry and IBT import).
///
/// Returns empty when split data is missing so callers can suppress sector display
/// rather than fabricating 33%/66% defaults.
pub fn extract_sector_boundaries(session: &SessionInfo) -> Vec<SectorBoundary> {
    let Some(split) = &session.split_time_info else {
        return Vec::new();
    };
    let Some(sectors) = &split.sectors else {
        return Vec::new();
    };
    sectors
        .iter()
        .filter_map(|s| {
            Some(SectorBoundary {
                sector_num: s.sector_num.unwrap_or(0),
                start_pct: s.sector_start_pct?,
            })
        })
        .collect()
}

/// Raw region starts from session YAML (for persistence / trace coach).
#[allow(dead_code)]
pub fn extract_region_starts(session: &SessionInfo) -> Vec<f64> {
    let Some(split) = &session.split_time_info else {
        return Vec::new();
    };
    let Some(sectors) = &split.sectors else {
        return Vec::new();
    };
    let raw: Vec<SectorBoundary> = sectors
        .iter()
        .filter_map(|s| {
            Some(SectorBoundary {
                sector_num: s.sector_num.unwrap_or(0),
                start_pct: s.sector_start_pct?,
            })
        })
        .collect();
    region_starts(&raw)
}

/// Per-lap sector timing state (live telemetry and batch import share this logic).
#[derive(Debug, Clone)]
pub struct SectorSplitState {
    normalized_bounds: Vec<SectorBoundary>,
    next_boundary_idx: usize,
    sector_start_time: f64,
    /// The start of the current sector was actually observed, so its time is whole.
    start_observed: bool,
    completed: Vec<(i32, f64)>,
    /// When `advance` last saw the car pass start/finish, while it is still
    /// near the line: the lap counter can change a frame after the wrap.
    line_crossing: Option<f64>,
}

impl SectorSplitState {
    /// State before any lap has been seen.
    pub fn idle() -> Self {
        Self {
            normalized_bounds: Vec::new(),
            next_boundary_idx: 0,
            sector_start_time: 0.0,
            start_observed: false,
            completed: Vec::new(),
            line_crossing: None,
        }
    }

    pub fn sync_bounds(&mut self, boundaries: &[SectorBoundary], current_pct: f32) {
        let normalized = normalize_sector_boundaries(boundaries);
        if normalized != self.normalized_bounds {
            self.normalized_bounds = normalized;
            self.next_boundary_idx = 0;
            self.skip_passed_boundaries(current_pct);
            if self.next_boundary_idx > 0 {
                // Splits arrived mid-lap: this sector began before we knew about it.
                self.start_observed = false;
            }
        }
    }

    pub fn reset_lap(
        &mut self,
        boundaries: &[SectorBoundary],
        lap_start_time: f64,
        start_pct: f32,
        start_observed: bool,
    ) {
        self.normalized_bounds = normalize_sector_boundaries(boundaries);
        self.next_boundary_idx = 0;
        self.sector_start_time = lap_start_time;
        self.start_observed = start_observed;
        self.completed.clear();
        self.line_crossing = None;
        self.skip_passed_boundaries(start_pct);
    }

    pub fn advance(&mut self, prev_pct: f32, prev_time: f64, curr_pct: f32, curr_time: f64) {
        if Self::is_pct_regression(prev_pct, curr_pct) {
            self.start_observed = false;
            self.line_crossing = None;
            return;
        }
        if Self::is_teleport(prev_pct, prev_time, curr_pct, curr_time) {
            self.next_boundary_idx = 0;
            self.skip_passed_boundaries(curr_pct);
            self.start_observed = false;
            self.line_crossing = None;
            return;
        }
        if is_line_wrap(prev_pct, curr_pct) {
            self.next_boundary_idx = 0;
            self.skip_passed_boundaries(curr_pct);
            self.line_crossing = Some(interpolate_line_crossing(
                prev_pct, prev_time, curr_pct, curr_time,
            ));
        } else if curr_pct >= LINE_CROSSING_STALE_PCT {
            self.line_crossing = None;
        }
        self.detect_forward_crossings(prev_pct, prev_time, curr_pct, curr_time);
    }

    /// Records the boundaries passed between a known point of the new lap
    /// (the line, or a frame after it) and the current frame.
    pub fn cross_from(&mut self, from_pct: f32, from_time: f64, curr_pct: f32, curr_time: f64) {
        self.detect_forward_crossings(from_pct, from_time, curr_pct, curr_time);
    }

    /// When the car last passed start/finish, if it is still near the line.
    pub fn line_crossing(&self) -> Option<f64> {
        self.line_crossing
    }

    pub fn finish_lap(&mut self, lap_end_time: f64) -> Vec<(i32, f64)> {
        self.record_final_sector(lap_end_time);
        self.completed.clone()
    }

    pub fn completed_sectors(&self) -> &[(i32, f64)] {
        &self.completed
    }

    fn is_pct_regression(prev_pct: f32, curr_pct: f32) -> bool {
        !is_line_wrap(prev_pct, curr_pct) && curr_pct + PCT_REGRESSION_EPS < prev_pct
    }

    fn is_teleport(prev_pct: f32, prev_time: f64, curr_pct: f32, curr_time: f64) -> bool {
        let jump = curr_pct - prev_pct;
        jump > TELEPORT_MIN_PCT && f64::from(jump) > TELEPORT_PCT_PER_S * (curr_time - prev_time)
    }

    fn skip_passed_boundaries(&mut self, lap_dist_pct: f32) {
        while self.next_boundary_idx < self.normalized_bounds.len() {
            let pct = self.normalized_bounds[self.next_boundary_idx].start_pct;
            if lap_dist_pct as f64 >= pct {
                self.next_boundary_idx += 1;
            } else {
                break;
            }
        }
    }

    fn detect_forward_crossings(
        &mut self,
        prev_pct: f32,
        prev_time: f64,
        curr_pct: f32,
        curr_time: f64,
    ) {
        while self.next_boundary_idx < self.normalized_bounds.len() {
            let boundary = &self.normalized_bounds[self.next_boundary_idx];
            let pct = boundary.start_pct;
            let crossed = prev_pct as f64 <= pct && curr_pct as f64 > pct;
            if !crossed {
                break;
            }
            let ratio = if (curr_pct - prev_pct).abs() > f32::EPSILON {
                ((pct - prev_pct as f64) / (curr_pct - prev_pct) as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let cross_time = prev_time + (curr_time - prev_time) * ratio;
            let sector_num = (self.next_boundary_idx + 1) as i32;
            let sector_ms = (cross_time - self.sector_start_time) * 1000.0;
            if self.start_observed && sector_ms >= MIN_SECTOR_MS {
                debug!(
                    sector = sector_num,
                    pct,
                    ms = sector_ms,
                    "sector crossing recorded"
                );
                self.completed.push((sector_num, sector_ms));
            }
            self.sector_start_time = cross_time;
            self.start_observed = true;
            self.next_boundary_idx += 1;
        }
    }

    fn record_final_sector(&mut self, lap_end_time: f64) {
        if self.normalized_bounds.is_empty() || !self.start_observed {
            return;
        }
        let final_sector = (self.normalized_bounds.len() + 1) as i32;
        if self.completed.iter().any(|(n, _)| *n == final_sector) {
            return;
        }
        let sector_ms = (lap_end_time - self.sector_start_time) * 1000.0;
        if sector_ms >= MIN_SECTOR_MS {
            debug!(
                sector = final_sector,
                ms = sector_ms,
                "final sector recorded at lap finish"
            );
            self.completed.push((final_sector, sector_ms));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds() -> Vec<SectorBoundary> {
        vec![
            SectorBoundary {
                sector_num: 0,
                start_pct: 0.0,
            },
            SectorBoundary {
                sector_num: 1,
                start_pct: 0.5,
            },
        ]
    }

    #[test]
    fn line_crossing_is_interpolated_on_lap_distance() {
        // 0.02 of a lap short of the line, then 0.06 past it: a quarter of the way.
        let t = interpolate_line_crossing(0.98, 10.0, 0.06, 10.1);
        assert!((t - 10.025).abs() < 1e-6, "{t}");
    }

    #[test]
    fn line_crossing_is_extrapolated_only_when_close() {
        let t = extrapolate_line_crossing(0.98, 10.0, 0.99, 10.1).unwrap();
        assert!((t - 10.2).abs() < 1e-4, "{t}");
        // Five frames' travel short of the line: too far to guess.
        assert_eq!(extrapolate_line_crossing(0.94, 10.0, 0.95, 10.1), None);
        // Not moving.
        assert_eq!(extrapolate_line_crossing(0.99, 10.0, 0.99, 10.1), None);
    }

    #[test]
    fn advance_keeps_the_wrap_only_near_the_line() {
        let mut state = SectorSplitState::idle();
        state.reset_lap(&bounds(), 0.0, 0.0, true);
        state.advance(0.98, 89.9, 0.02, 90.0);
        let at = state.line_crossing().unwrap();
        assert!((at - 89.95).abs() < 1e-4, "{at}");
        state.advance(0.02, 90.0, 0.2, 92.0);
        assert!(state.line_crossing().is_some());
        state.advance(0.2, 92.0, 0.55, 95.0);
        assert_eq!(state.line_crossing(), None);
    }

    #[test]
    fn a_regression_forgets_the_wrap() {
        let mut state = SectorSplitState::idle();
        state.reset_lap(&bounds(), 0.0, 0.0, true);
        state.advance(0.98, 89.9, 0.02, 90.0);
        state.advance(0.02, 90.0, -1.0, 90.1);
        assert_eq!(state.line_crossing(), None);
    }

    #[test]
    fn cross_from_the_line_records_a_boundary_in_the_same_frame() {
        let mut state = SectorSplitState::idle();
        let b = vec![
            SectorBoundary {
                sector_num: 0,
                start_pct: 0.0,
            },
            SectorBoundary {
                sector_num: 1,
                start_pct: 0.001,
            },
        ];
        state.reset_lap(&b, 88.0, 0.0, true);
        state.cross_from(0.0, 88.0, 0.002, 90.0);
        // Too short to count, but the next sector now starts at the boundary.
        assert!(state.completed_sectors().is_empty());
        assert!((state.sector_start_time - 89.0).abs() < 0.01);
    }
}
