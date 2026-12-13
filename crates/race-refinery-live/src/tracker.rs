use pitwall::SessionInfo;

use race_refinery_telemetry::{track_identity, SectorBoundary};

use super::competitors::{build_roster, RosterEntry};
use super::lap_signals::{is_flying_lap, lap_completed};
use super::player_frame::AnalysisFrame;
use super::sector_state::{
    current_sector_from_pct, display_sector_boundaries, extrapolate_line_crossing,
    interpolate_line_crossing, is_line_wrap, sector_count, SectorSplitState,
};
use super::snapshot::{LiveFinishedLap, LiveSectorProgress, LiveSnapshot};

/// How close to start/finish a frame must be to count as the start of a lap.
const LAP_CHANGE_LINE_PCT: f32 = 0.05;
const JOIN_LINE_PCT: f32 = 0.01;
/// Frames further apart than this do not time the line: the car was not seen
/// driving across it (a pause, a tow, a stalled feed).
const LINE_MAX_FRAME_GAP_S: f64 = 1.0;

/// Where one lap ends and the next begins, worked out from the frames around
/// the line.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LineCrossing {
    time: f64,
    /// A point on the new lap from which to look for boundaries up to the
    /// current frame; `None` when the car has not reached the line yet.
    from: Option<(f32, f64)>,
}

#[derive(Default)]
struct LapAccum {
    frames: u32,
    pit_frames: u32,
    min_dist_pct: f32,
    max_dist_pct: f32,
    start_on_pit: bool,
    end_on_pit: bool,
}

pub struct LiveTracker {
    track: String,
    car: String,
    session_type: String,
    current_lap: i32,
    sector_state: SectorSplitState,
    sector_state_active: bool,
    prev_lap_dist_pct: Option<f32>,
    prev_session_time: Option<f64>,
    /// Sectors from the lap that just ended; exposed once on the first snapshot after a lap change.
    pending_lap_sectors: Option<Vec<(i32, f64)>>,
    /// Sum of the sectors of the lap that just ended, when every one was recorded.
    finished_sector_sum_ms: Option<f64>,
    /// The lap that most recently ended; on every snapshot until the next one ends.
    finished_lap: Option<LiveFinishedLap>,
    roster: Vec<RosterEntry>,
    player_car_idx: i32,
    lap_accum: LapAccum,
    last_finished_flying: Option<bool>,
    last_finished_completed: bool,
}

impl LiveTracker {
    pub fn new() -> Self {
        Self {
            track: String::new(),
            car: String::new(),
            session_type: String::new(),
            current_lap: 0,
            sector_state: SectorSplitState::idle(),
            sector_state_active: false,
            prev_lap_dist_pct: None,
            prev_session_time: None,
            pending_lap_sectors: None,
            finished_sector_sum_ms: None,
            finished_lap: None,
            roster: Vec::new(),
            player_car_idx: -1,
            lap_accum: LapAccum::default(),
            last_finished_flying: None,
            last_finished_completed: false,
        }
    }

    pub fn track(&self) -> &str {
        &self.track
    }

    pub fn roster(&self) -> &[RosterEntry] {
        &self.roster
    }

    pub fn player_car_idx(&self) -> i32 {
        self.player_car_idx
    }

    /// Completed sector splits for the current lap (test / diagnostics).
    #[cfg(test)]
    pub fn completed_sectors(&self) -> &[(i32, f64)] {
        self.sector_state.completed_sectors()
    }

    /// Whether the most recently finished lap looked like a flying lap.
    pub fn last_finished_flying(&self) -> Option<bool> {
        self.last_finished_flying
    }

    pub fn last_finished_completed(&self) -> bool {
        self.last_finished_completed
    }

    /// Clear per-session lap and sector state. Used when the track changes
    /// (driver moved to a new session) so deltas and bests don't carry over.
    pub fn reset_session(&mut self) {
        self.current_lap = 0;
        self.sector_state = SectorSplitState::idle();
        self.sector_state_active = false;
        self.prev_lap_dist_pct = None;
        self.prev_session_time = None;
        self.pending_lap_sectors = None;
        self.finished_sector_sum_ms = None;
        self.finished_lap = None;
        self.lap_accum = LapAccum::default();
        self.last_finished_flying = None;
        self.last_finished_completed = false;
    }

    pub fn set_session_meta(&mut self, session: &SessionInfo) {
        self.roster = build_roster(session);
        if let Some(driver_info) = &session.driver_info {
            if let Some(idx) = driver_info.driver_car_idx {
                self.player_car_idx = idx;
            }
        }
        let weekend = &session.weekend_info;
        let name = if weekend.track_display_name.is_empty() {
            &weekend.track_name
        } else {
            &weekend.track_display_name
        };
        self.track = track_identity(name, weekend.track_config_name.as_deref());
        self.car = extract_car_name(session);
        let idx = session.session_info.current_session_num;
        self.session_type = session
            .session_info
            .sessions
            .iter()
            .find(|s| s.session_num == idx)
            .and_then(|s| {
                s.session_name
                    .as_ref()
                    .filter(|n| !n.is_empty())
                    .cloned()
                    .or_else(|| Some(s.session_type.clone()))
            })
            .unwrap_or_else(|| "Session".into());
    }

    pub fn update(&mut self, frame: &AnalysisFrame, bounds: &[SectorBoundary]) {
        if self.sector_state_active {
            self.sector_state.sync_bounds(bounds, frame.lap_dist_pct);
        }

        if frame.lap != self.current_lap {
            if frame.lap < self.current_lap {
                // The lap count went back (a new session on the same track): the
                // lap kept from before is not the one just ended.
                self.finished_lap = None;
            }
            let line = if self.current_lap > 0 && frame.lap == self.current_lap + 1 {
                self.line_crossing(frame)
            } else {
                None
            };
            if self.current_lap > 0 && frame.lap > self.current_lap {
                let lap_end = line.map_or(frame.session_time, |l| l.time);
                let finished = self.sector_state.finish_lap(lap_end);
                let count = sector_count(bounds);
                self.finished_sector_sum_ms = (count > 0 && finished.len() == count)
                    .then(|| finished.iter().map(|(_, ms)| ms).sum());
                self.finished_lap = Some(LiveFinishedLap {
                    lap: self.current_lap,
                    sectors: sector_progress(count, &finished),
                });
                self.pending_lap_sectors = Some(finished);
                let completed =
                    lap_completed(self.lap_accum.min_dist_pct, self.lap_accum.max_dist_pct);
                let pit_ratio = if self.lap_accum.frames > 0 {
                    self.lap_accum.pit_frames as f64 / self.lap_accum.frames as f64
                } else {
                    0.0
                };
                self.last_finished_flying = Some(is_flying_lap(
                    pit_ratio,
                    completed,
                    self.lap_accum.start_on_pit,
                    self.lap_accum.end_on_pit,
                ));
                self.last_finished_completed = completed;
            }
            // Joining the session, or a tow that bumps the counter, lands mid-lap:
            // only a frame beside the line observed the lap's start.
            let tolerance = if self.current_lap > 0 && frame.lap == self.current_lap + 1 {
                LAP_CHANGE_LINE_PCT
            } else {
                JOIN_LINE_PCT
            };
            let pct = frame.lap_dist_pct;
            let at_line = (0.0..=tolerance).contains(&pct) || pct >= 1.0 - tolerance;
            self.current_lap = frame.lap;
            if let Some(line) = line {
                // The last sector of the lap just finished ends where this one starts.
                self.sector_state.reset_lap(bounds, line.time, 0.0, at_line);
                if let Some((from_pct, from_time)) = line.from {
                    self.sector_state
                        .cross_from(from_pct, from_time, pct, frame.session_time);
                }
            } else {
                // Lap counter can increment before LapDistPct wraps; treat high pct as lap start.
                let start_pct = if at_line && pct > 0.5 { 0.0 } else { pct };
                self.sector_state
                    .reset_lap(bounds, frame.session_time, start_pct, at_line);
            }
            self.sector_state_active = true;
            self.lap_accum = LapAccum::default();
            self.prev_lap_dist_pct = Some(frame.lap_dist_pct);
            self.prev_session_time = Some(frame.session_time);
            self.record_lap_frame(frame);
            return;
        }

        self.record_lap_frame(frame);

        if let Some(prev_pct) = self.prev_lap_dist_pct {
            let prev_time = self.prev_session_time.unwrap_or(frame.session_time);
            self.sector_state
                .advance(prev_pct, prev_time, frame.lap_dist_pct, frame.session_time);
        }
        self.prev_lap_dist_pct = Some(frame.lap_dist_pct);
        self.prev_session_time = Some(frame.session_time);
    }

    /// When the car crossed start/finish, for a frame on which the lap counter
    /// went up by one. Covers the three orders the sim gives: the counter
    /// changes on the frame where `LapDistPct` wraps, before it (the car is still
    /// short of the line), or after it (the wrap was already seen by `advance`).
    /// `None` when no frame just before this one saw the car driving across.
    fn line_crossing(&self, frame: &AnalysisFrame) -> Option<LineCrossing> {
        let prev_pct = self.prev_lap_dist_pct?;
        let prev_time = self.prev_session_time?;
        let (pct, time) = (frame.lap_dist_pct, frame.session_time);
        if !(time > prev_time && time - prev_time <= LINE_MAX_FRAME_GAP_S) {
            return None;
        }
        if is_line_wrap(prev_pct, pct) {
            let at = interpolate_line_crossing(prev_pct, prev_time, pct, time);
            return Some(LineCrossing {
                time: at,
                from: Some((0.0, at)),
            });
        }
        if pct < 0.5 && prev_pct <= pct {
            return self.sector_state.line_crossing().map(|at| LineCrossing {
                time: at,
                from: Some((prev_pct, prev_time)),
            });
        }
        if pct > 0.5 {
            return extrapolate_line_crossing(prev_pct, prev_time, pct, time).map(|at| {
                LineCrossing {
                    time: at,
                    from: None,
                }
            });
        }
        None
    }

    /// Sum of the sectors of the lap that most recently ended, once, when every
    /// sector of it was recorded.
    pub fn take_finished_sector_sum(&mut self) -> Option<f64> {
        self.finished_sector_sum_ms.take()
    }

    #[cfg(test)]
    pub(crate) fn set_finished_sector_sum(&mut self, sum_ms: Option<f64>) {
        self.finished_sector_sum_ms = sum_ms;
    }

    fn record_lap_frame(&mut self, frame: &AnalysisFrame) {
        self.lap_accum.frames += 1;
        if frame.on_pit_road {
            self.lap_accum.pit_frames += 1;
        }
        if self.lap_accum.frames == 1 {
            self.lap_accum.min_dist_pct = frame.lap_dist_pct;
            self.lap_accum.max_dist_pct = frame.lap_dist_pct;
            self.lap_accum.start_on_pit = frame.on_pit_road;
            self.lap_accum.end_on_pit = frame.on_pit_road;
        } else {
            self.lap_accum.min_dist_pct = self.lap_accum.min_dist_pct.min(frame.lap_dist_pct);
            self.lap_accum.max_dist_pct = self.lap_accum.max_dist_pct.max(frame.lap_dist_pct);
            self.lap_accum.end_on_pit = frame.on_pit_road;
        }
    }

    pub fn snapshot_from_frame(
        &mut self,
        frame: &AnalysisFrame,
        bounds: &[SectorBoundary],
    ) -> LiveSnapshot {
        self.update(frame, bounds);

        let count = sector_count(bounds);
        let current_sector = if count > 0 {
            current_sector_from_pct(frame.lap_dist_pct, bounds)
        } else {
            1
        };

        let sector_source = self
            .pending_lap_sectors
            .take()
            .unwrap_or_else(|| self.sector_state.completed_sectors().to_vec());

        let sectors = sector_progress(count, &sector_source);

        LiveSnapshot {
            track: self.track.clone(),
            car: self.car.clone(),
            session_type: self.session_type.clone(),
            lap: self.current_lap,
            last_lap_valid: false,
            fuel_level: frame.fuel_level,
            speed: frame.speed,
            lap_dist_pct: frame.lap_dist_pct,
            throttle: frame.throttle,
            brake: frame.brake,
            throttle_raw: frame.throttle_raw,
            brake_raw: frame.brake_raw,
            clutch: frame.clutch,
            clutch_raw: frame.clutch_raw,
            handbrake_raw: frame.handbrake_raw,
            lat: frame.lat,
            lon: frame.lon,
            current_sector,
            sector_boundaries: display_sector_boundaries(bounds),
            sectors,
            finished_lap: self.finished_lap.clone(),
            lf_temp: frame.lf_temp,
            rf_temp: frame.rf_temp,
            lr_temp: frame.lr_temp,
            rr_temp: frame.rr_temp,
            on_pit_road: frame.on_pit_road,
            // Lap clock and field data merged from CarIdx in the live loop.
            ..Default::default()
        }
    }
}

impl Default for LiveTracker {
    fn default() -> Self {
        Self::new()
    }
}

/// One entry per sector of the track, filled in from the recorded times.
fn sector_progress(count: usize, recorded: &[(i32, f64)]) -> Vec<LiveSectorProgress> {
    (1..=count as i32)
        .map(|n| {
            let done = recorded.iter().find(|(s, _)| *s == n);
            LiveSectorProgress {
                sector_num: n,
                time_ms: done.map(|(_, ms)| *ms),
                completed: done.is_some(),
            }
        })
        .collect()
}

fn extract_car_name(session: &SessionInfo) -> String {
    if let Some(driver_info) = &session.driver_info {
        let car_idx = driver_info.driver_car_idx.unwrap_or(-1);
        if let Some(drivers) = &driver_info.drivers {
            for driver in drivers {
                if driver.car_idx == car_idx {
                    return driver
                        .car_screen_name
                        .clone()
                        .or_else(|| driver.car_path.clone())
                        .unwrap_or_else(|| "Unknown Car".into());
                }
            }
        }
    }
    "Unknown Car".into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sector_state::MIN_SECTOR_MS;
    use race_refinery_telemetry::SectorBoundary;

    fn boundary(sector_num: i32, start_pct: f64) -> SectorBoundary {
        SectorBoundary {
            sector_num,
            start_pct,
        }
    }

    fn frame(lap: i32, pct: f32, session_time: f64) -> AnalysisFrame {
        AnalysisFrame {
            session_num: 0,
            lap,
            lap_dist_pct: pct,
            speed: 0.0,
            throttle: 0.0,
            brake: 0.0,
            throttle_raw: None,
            brake_raw: None,
            clutch: None,
            clutch_raw: None,
            handbrake_raw: None,
            steering: 0.0,
            gear: 0,
            fuel_level: 0.0,
            on_pit_road: false,
            session_time,
            lat: None,
            lon: None,
            lf_temp: 0.0,
            rf_temp: 0.0,
            lr_temp: 0.0,
            rr_temp: 0.0,
        }
    }

    fn default_bounds() -> Vec<SectorBoundary> {
        vec![boundary(0, 0.0), boundary(1, 0.34), boundary(2, 0.72)]
    }

    #[test]
    fn sector_crossings_at_splits() {
        let mut tracker = LiveTracker::new();
        let bounds = default_bounds();
        tracker.update(&frame(1, 0.0, 0.0), &bounds);
        tracker.update(&frame(1, 0.35, 34.0), &bounds);
        tracker.update(&frame(1, 0.73, 72.0), &bounds);
        assert_eq!(tracker.completed_sectors().len(), 2);

        let snap = tracker.snapshot_from_frame(&frame(2, 0.01, 100.0), &bounds);
        let completed: Vec<_> = snap
            .sectors
            .iter()
            .filter(|s| s.completed)
            .map(|s| s.sector_num)
            .collect();
        assert_eq!(completed, vec![1, 2, 3]);
        assert_eq!(snap.sectors.len(), 3);
    }

    #[test]
    fn mid_lap_join_skips_passed_splits() {
        let mut tracker = LiveTracker::new();
        let bounds = default_bounds();
        tracker.update(&frame(1, 0.50, 50.0), &bounds);
        assert_eq!(tracker.completed_sectors().len(), 0);
        tracker.update(&frame(1, 0.73, 72.0), &bounds);
        // S2 began before we joined, so only S3 is a whole sector.
        assert_eq!(tracker.completed_sectors().len(), 0);
        tracker.update(&frame(2, 0.01, 100.0), &bounds);
        let finished = tracker.pending_lap_sectors.clone().unwrap();
        assert_eq!(finished.iter().map(|s| s.0).collect::<Vec<_>>(), vec![3]);
    }

    #[test]
    fn joining_in_the_last_sector_records_nothing() {
        let mut tracker = LiveTracker::new();
        let bounds = default_bounds();
        tracker.update(&frame(1, 0.95, 95.0), &bounds);
        tracker.update(&frame(2, 0.01, 100.0), &bounds);
        assert_eq!(tracker.pending_lap_sectors, Some(Vec::new()));
        tracker.update(&frame(2, 0.35, 134.0), &bounds);
        assert_eq!(tracker.completed_sectors()[0].0, 1);
    }

    #[test]
    fn tow_to_the_pits_records_no_sector() {
        let mut tracker = LiveTracker::new();
        let bounds = default_bounds();
        tracker.update(&frame(1, 0.0, 0.0), &bounds);
        tracker.update(&frame(1, 0.20, 15.0), &bounds);
        tracker.update(&frame(1, 0.95, 15.1), &bounds);
        assert!(tracker.completed_sectors().is_empty());
        // The sim reports -1 while the car is out of the world.
        tracker.update(&frame(1, -1.0, 16.0), &bounds);
        tracker.update(&frame(1, 0.95, 16.1), &bounds);
        tracker.update(&frame(2, 0.01, 60.0), &bounds);
        assert_eq!(tracker.pending_lap_sectors, Some(Vec::new()));
    }

    #[test]
    fn no_spurious_sectors_on_single_tick() {
        let mut tracker = LiveTracker::new();
        let bounds = default_bounds();
        tracker.update(&frame(1, 0.0, 0.0), &bounds);
        tracker.update(&frame(1, 0.80, 80.0), &bounds);
        assert!(tracker.completed_sectors().len() <= 2);
        for (_, ms) in tracker.completed_sectors() {
            assert!(*ms >= MIN_SECTOR_MS);
        }
    }

    #[test]
    fn lap_start_desync_high_pct_still_records_sectors() {
        let mut tracker = LiveTracker::new();
        let bounds = default_bounds();
        tracker.update(&frame(1, 0.999, 0.0), &bounds);
        tracker.update(&frame(1, 0.01, 1.0), &bounds);
        tracker.update(&frame(1, 0.35, 35.0), &bounds);
        tracker.update(&frame(1, 0.73, 73.0), &bounds);
        assert_eq!(tracker.completed_sectors().len(), 2);

        let snap = tracker.snapshot_from_frame(&frame(2, 0.01, 100.0), &bounds);
        let completed: Vec<_> = snap
            .sectors
            .iter()
            .filter(|s| s.completed)
            .map(|s| s.sector_num)
            .collect();
        assert_eq!(completed, vec![1, 2, 3]);
    }

    #[test]
    fn four_sector_track_dynamic_sectors() {
        let bounds = vec![
            boundary(0, 0.0),
            boundary(1, 0.26),
            boundary(2, 0.51),
            boundary(3, 0.69),
        ];
        let mut tracker = LiveTracker::new();
        tracker.update(&frame(1, 0.0, 0.0), &bounds);
        tracker.update(&frame(1, 0.27, 20.0), &bounds);
        tracker.update(&frame(1, 0.55, 38.0), &bounds);
        tracker.update(&frame(1, 0.73, 55.0), &bounds);
        assert_eq!(tracker.completed_sectors().len(), 3);

        let snap = tracker.snapshot_from_frame(&frame(1, 0.80, 60.0), &bounds);
        assert_eq!(snap.sectors.len(), 4);
        assert_eq!(snap.current_sector, 4);
    }

    // --- Made-up laps sampled at 10 Hz ---------------------------------------

    /// A lap of `LAP_S` seconds whose speed swings between 0.4 and 1.6 times
    /// the average, three times a lap, so the car is braking or accelerating
    /// across the line and the boundaries.
    const LAP_S: f64 = 90.0;
    const SWING: f64 = 0.6;
    const SWINGS: f64 = 3.0;
    const PHASE: f64 = 1.1;

    /// Laps driven (whole and fraction) `t` seconds after the first line crossing.
    fn laps_at(t: f64) -> f64 {
        let w = 2.0 * std::f64::consts::PI * SWINGS / LAP_S;
        t / LAP_S + SWING * ((w * t + PHASE).sin() - PHASE.sin()) / (w * LAP_S)
    }

    /// Seconds into a lap at which the car reaches `pct` of it.
    fn true_time_at(pct: f64) -> f64 {
        let (mut lo, mut hi) = (0.0, LAP_S);
        for _ in 0..100 {
            let mid = (lo + hi) / 2.0;
            if laps_at(mid) < pct {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (lo + hi) / 2.0
    }

    /// True sector times of one lap for these boundaries.
    fn true_sectors(bounds: &[SectorBoundary]) -> Vec<f64> {
        let mut edges: Vec<f64> = region_starts_for_test(bounds)
            .into_iter()
            .map(true_time_at)
            .collect();
        edges.push(LAP_S);
        edges.windows(2).map(|w| (w[1] - w[0]) * 1000.0).collect()
    }

    fn region_starts_for_test(bounds: &[SectorBoundary]) -> Vec<f64> {
        crate::sector_state::region_starts(bounds)
    }

    /// How the sim's lap counter lines up with the `LapDistPct` wrap.
    #[derive(Clone, Copy)]
    enum Order {
        /// Changes on the frame where `LapDistPct` wraps.
        Together,
        /// Changes a frame before the wrap.
        CounterFirst,
        /// Changes a frame after the wrap.
        WrapFirst,
    }

    /// Drives three laps and a bit, frames every 100 ms from `offset_ms`, with
    /// `skip` giving times (s) at which no frame arrives. Returns each finished
    /// lap's sectors.
    fn drive(
        bounds: &[SectorBoundary],
        offset_ms: f64,
        order: Order,
        skip: impl Fn(f64) -> bool,
    ) -> Vec<Vec<(i32, f64)>> {
        let lead = match order {
            Order::Together => 0.0,
            Order::CounterFirst => 0.1,
            Order::WrapFirst => -0.1,
        };
        let mut tracker = LiveTracker::new();
        let mut laps = Vec::new();
        let mut i = 0;
        loop {
            let t = offset_ms / 1000.0 + f64::from(i) * 0.1;
            i += 1;
            if t > 3.0 * LAP_S + 2.0 {
                break;
            }
            if skip(t) {
                continue;
            }
            let pos = laps_at(t);
            let pct = pos.fract() as f32;
            let lap = laps_at(t + lead).floor() as i32 + 1;
            tracker.update(&frame(lap, pct, t), bounds);
            if let Some(done) = tracker.pending_lap_sectors.take() {
                laps.push(done);
            }
        }
        laps
    }

    /// Laps 2 and 3 (lap 1 begins with the car joining at the line) are
    /// within `tol_ms` of the true sector times and add up to the lap.
    fn assert_exact(laps: &[Vec<(i32, f64)>], bounds: &[SectorBoundary], tol_ms: f64, what: &str) {
        let truth = true_sectors(bounds);
        assert!(laps.len() >= 3, "{what}: {} laps", laps.len());
        for (n, lap) in laps.iter().enumerate().skip(1).take(2) {
            let got: Vec<f64> = (1..=truth.len() as i32)
                .map(|s| {
                    lap.iter()
                        .find(|(num, _)| *num == s)
                        .unwrap_or_else(|| panic!("{what}: lap {} has no sector {s}", n + 1))
                        .1
                })
                .collect();
            for (s, (g, t)) in got.iter().zip(&truth).enumerate() {
                assert!(
                    (g - t).abs() <= tol_ms,
                    "{what}: lap {} sector {} is {g:.2} ms, true {t:.2}",
                    n + 1,
                    s + 1
                );
            }
            let sum: f64 = got.iter().sum();
            assert!(
                (sum - LAP_S * 1000.0).abs() <= tol_ms,
                "{what}: lap {} sectors add up to {sum:.2} ms",
                n + 1
            );
        }
    }

    fn four_sector_bounds() -> Vec<SectorBoundary> {
        vec![
            boundary(0, 0.0),
            boundary(1, 0.26),
            boundary(2, 0.51),
            boundary(3, 0.69),
        ]
    }

    const OFFSETS_MS: [f64; 5] = [0.0, 13.0, 50.0, 87.0, 99.0];

    #[test]
    fn sectors_are_exact_and_add_up_to_the_lap() {
        for bounds in [default_bounds(), four_sector_bounds()] {
            for offset in OFFSETS_MS {
                let laps = drive(&bounds, offset, Order::Together, |_| false);
                assert_exact(&laps, &bounds, 3.0, &format!("offset {offset}"));
            }
        }
    }

    #[test]
    fn lap_counter_before_the_wrap_still_times_the_line() {
        for bounds in [default_bounds(), four_sector_bounds()] {
            for offset in OFFSETS_MS {
                let laps = drive(&bounds, offset, Order::CounterFirst, |_| false);
                assert_exact(
                    &laps,
                    &bounds,
                    3.0,
                    &format!("counter first, offset {offset}"),
                );
            }
        }
    }

    #[test]
    fn lap_counter_after_the_wrap_uses_the_wrap() {
        for bounds in [default_bounds(), four_sector_bounds()] {
            for offset in OFFSETS_MS {
                let laps = drive(&bounds, offset, Order::WrapFirst, |_| false);
                assert_exact(&laps, &bounds, 3.0, &format!("wrap first, offset {offset}"));
            }
        }
    }

    #[test]
    fn a_300_ms_gap_across_the_line_stays_within_10_ms() {
        let bounds = default_bounds();
        for offset in OFFSETS_MS {
            // Drop the frames either side of each line crossing: a 300 ms gap.
            let laps = drive(&bounds, offset, Order::Together, |t| {
                let since = t - (t / LAP_S).round() * LAP_S;
                since.abs() < 0.1 && t > 1.0
            });
            assert_exact(&laps, &bounds, 10.0, &format!("gap, offset {offset}"));
        }
    }

    #[test]
    fn line_crossing_is_not_worked_out_across_a_long_gap() {
        let mut tracker = LiveTracker::new();
        let bounds = default_bounds();
        tracker.update(&frame(1, 0.0, 0.0), &bounds);
        tracker.update(&frame(1, 0.35, 34.0), &bounds);
        tracker.update(&frame(1, 0.73, 72.0), &bounds);
        tracker.update(&frame(1, 0.98, 98.0), &bounds);
        tracker.update(&frame(2, 0.01, 100.0), &bounds);
        // Two seconds between frames: the lap ends on the frame, as before.
        // S3 began at 71 s, interpolated between the frames at 34 s and 72 s.
        let finished = tracker.pending_lap_sectors.clone().unwrap();
        let s3 = finished.iter().find(|s| s.0 == 3).unwrap().1;
        assert!((s3 - 29_000.0).abs() < 1.0, "{s3}");
    }

    #[test]
    fn sector_sum_is_kept_only_when_every_sector_was_recorded() {
        let bounds = default_bounds();
        let mut tracker = LiveTracker::new();
        let mut sums = Vec::new();
        for i in 0..(2 * 900 + 20) {
            let t = f64::from(i) * 0.1;
            let pos = laps_at(t);
            tracker.update(
                &frame(pos.floor() as i32 + 1, pos.fract() as f32, t),
                &bounds,
            );
            if let Some(sum) = tracker.take_finished_sector_sum() {
                sums.push(sum);
            }
        }
        // Lap 1 is whole (it began on the line at the first frame); lap 2 too.
        assert_eq!(sums.len(), 2, "{sums:?}");
        assert!((sums[1] - LAP_S * 1000.0).abs() < 3.0, "{sums:?}");
        assert_eq!(tracker.take_finished_sector_sum(), None);

        // A lap joined mid-way has no sum.
        let mut joined = LiveTracker::new();
        joined.update(&frame(1, 0.50, 50.0), &bounds);
        joined.update(&frame(1, 0.99, 99.0), &bounds);
        joined.update(&frame(2, 0.001, 99.1), &bounds);
        assert_eq!(joined.take_finished_sector_sum(), None);
    }

    fn done(lap: &LiveFinishedLap) -> Vec<(i32, Option<f64>)> {
        lap.sectors
            .iter()
            .map(|s| (s.sector_num, s.completed.then_some(s.time_ms).flatten()))
            .collect()
    }

    #[test]
    fn finished_lap_stays_on_the_snapshot_until_the_next_lap_ends() {
        let bounds = default_bounds();
        let mut tracker = LiveTracker::new();
        let first = tracker.snapshot_from_frame(&frame(1, 0.0, 0.0), &bounds);
        assert_eq!(first.finished_lap, None);
        tracker.snapshot_from_frame(&frame(1, 0.35, 34.0), &bounds);
        tracker.snapshot_from_frame(&frame(1, 0.73, 72.0), &bounds);

        let change = tracker.snapshot_from_frame(&frame(2, 0.01, 100.0), &bounds);
        let finished = change.finished_lap.clone().unwrap();
        assert_eq!(finished.lap, 1);
        let times = done(&finished);
        assert_eq!(times.len(), 3);
        assert!(times.iter().all(|(_, ms)| ms.is_some()), "{times:?}");

        // Later snapshots of lap 2 still carry it; the live list has moved on.
        let later = tracker.snapshot_from_frame(&frame(2, 0.36, 134.0), &bounds);
        assert_eq!(later.finished_lap, Some(finished.clone()));
        assert_eq!(later.sectors.iter().filter(|s| s.completed).count(), 1);

        // Replaced at the next lap end.
        tracker.snapshot_from_frame(&frame(2, 0.73, 172.0), &bounds);
        let next = tracker.snapshot_from_frame(&frame(3, 0.01, 200.0), &bounds);
        assert_eq!(next.finished_lap.as_ref().map(|l| l.lap), Some(2));
        assert_ne!(next.finished_lap, Some(finished));
    }

    #[test]
    fn finished_lap_of_a_joined_lap_marks_unrecorded_sectors() {
        let bounds = default_bounds();
        let mut tracker = LiveTracker::new();
        tracker.snapshot_from_frame(&frame(1, 0.50, 50.0), &bounds);
        tracker.snapshot_from_frame(&frame(1, 0.73, 72.0), &bounds);
        let snap = tracker.snapshot_from_frame(&frame(2, 0.01, 100.0), &bounds);
        let finished = snap.finished_lap.unwrap();
        assert_eq!(finished.lap, 1);
        let times = done(&finished);
        assert_eq!(times[0], (1, None));
        assert_eq!(times[1], (2, None));
        assert!(times[2].1.is_some(), "{times:?}");
    }

    #[test]
    fn finished_lap_is_replaced_even_with_no_sector_recorded() {
        let bounds = default_bounds();
        let mut tracker = LiveTracker::new();
        tracker.snapshot_from_frame(&frame(1, 0.0, 0.0), &bounds);
        tracker.snapshot_from_frame(&frame(1, 0.35, 34.0), &bounds);
        tracker.snapshot_from_frame(&frame(2, 0.01, 100.0), &bounds);
        // Lap 2 is towed: nothing recorded, but lap 2 still replaces lap 1.
        tracker.snapshot_from_frame(&frame(2, 0.20, 115.0), &bounds);
        tracker.snapshot_from_frame(&frame(2, 0.95, 115.1), &bounds);
        let snap = tracker.snapshot_from_frame(&frame(3, 0.01, 160.0), &bounds);
        let finished = snap.finished_lap.unwrap();
        assert_eq!(finished.lap, 2);
        assert!(done(&finished).iter().all(|(_, ms)| ms.is_none()));
    }

    #[test]
    fn reset_session_clears_the_finished_lap() {
        let bounds = default_bounds();
        let mut tracker = LiveTracker::new();
        tracker.snapshot_from_frame(&frame(1, 0.0, 0.0), &bounds);
        tracker.snapshot_from_frame(&frame(2, 0.01, 100.0), &bounds);
        assert!(tracker.finished_lap.is_some());
        tracker.reset_session();
        let snap = tracker.snapshot_from_frame(&frame(1, 0.5, 300.0), &bounds);
        assert_eq!(snap.finished_lap, None);
    }

    #[test]
    fn lap_count_going_back_clears_the_finished_lap() {
        let bounds = default_bounds();
        let mut tracker = LiveTracker::new();
        tracker.snapshot_from_frame(&frame(1, 0.0, 0.0), &bounds);
        tracker.snapshot_from_frame(&frame(1, 0.50, 50.0), &bounds);
        tracker.snapshot_from_frame(&frame(2, 0.01, 100.0), &bounds);
        tracker.snapshot_from_frame(&frame(2, 0.50, 150.0), &bounds);
        let ended = tracker.snapshot_from_frame(&frame(3, 0.01, 200.0), &bounds);
        assert_eq!(ended.finished_lap.as_ref().map(|l| l.lap), Some(2));

        // A new session on the same track: the count goes back to 0.
        let back = tracker.snapshot_from_frame(&frame(0, 0.90, 400.0), &bounds);
        assert_eq!(back.finished_lap, None);
        let lap_one = tracker.snapshot_from_frame(&frame(1, 0.01, 410.0), &bounds);
        assert_eq!(lap_one.finished_lap, None);
        let mid = tracker.snapshot_from_frame(&frame(1, 0.50, 460.0), &bounds);
        assert_eq!(mid.finished_lap, None);

        // Set again when lap 1 of the new session ends.
        let next = tracker.snapshot_from_frame(&frame(2, 0.01, 510.0), &bounds);
        assert_eq!(next.finished_lap.as_ref().map(|l| l.lap), Some(1));
    }
}
