use std::collections::{BTreeMap, HashMap, HashSet};

use race_refinery_live::{LiveFinishedLap, LiveSectorProgress, LiveSnapshot};

use race_refinery_settings::AppSettings;

use super::super::super::phrasing::{
    push_fuel_status, push_gap_seconds, push_lap_time_callout, push_position,
    push_sector_time_callout, push_uint,
};
use super::super::super::queue::SpeechPriority;
use super::super::super::speech::{SpeechPlan, SpeechUnit};
use super::super::candidate::{Candidate, Mark};
use super::super::context::RaceContext;
use super::super::helpers::{
    chatter_allows_normal, chatter_is_verbose, estimate_laps_remaining, push_off_best,
    push_versus_previous_lap, wrap_with_radio, PACE_WINDOW_MS,
};
use super::super::rule::Rule;

/// A sector compared with the best as it stood when the sector was driven,
/// waiting to be spoken.
#[derive(Debug, Clone, Copy)]
struct SectorResult {
    ms: f64,
    /// The best before this sector; `None` the first time through.
    prev_best: Option<f64>,
}

/// A sector of one lap: (lap number, sector number).
type SectorKey = (i32, i32);

pub struct PaceRule {
    tracked_lap: i32,
    /// Sectors already compared with their best, so none is compared twice.
    compared: HashSet<SectorKey>,
    /// Compared sectors that may still be spoken, oldest first.
    sector_results: BTreeMap<SectorKey, SectorResult>,
    /// The lap whose lap callout was last prepared.
    lap_callout_for: Option<i32>,
    best_sector_ms: HashMap<i32, f64>,
    best_lap_ms: Option<f64>,
    /// Time of the lap just finished, kept only while it was valid, so the
    /// next lap can be compared with it.
    previous_valid_lap_ms: Option<f64>,
    last_lap_seen: Option<f64>,
    pending_lap_plan: Option<SpeechPlan>,
    last_announced_position: Option<i32>,
}

impl PaceRule {
    pub fn new() -> Self {
        Self {
            tracked_lap: 0,
            compared: HashSet::new(),
            sector_results: BTreeMap::new(),
            lap_callout_for: None,
            best_sector_ms: HashMap::new(),
            best_lap_ms: None,
            previous_valid_lap_ms: None,
            last_lap_seen: None,
            pending_lap_plan: None,
            last_announced_position: None,
        }
    }
}

impl Default for PaceRule {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PaceRule {
    fn id(&self) -> &'static str {
        "pace"
    }

    fn before_tick(&mut self, ctx: &RaceContext<'_>, settings: &AppSettings) {
        let snap = ctx.snap;
        if snap.lap < self.tracked_lap {
            // The lap count went back (a restarted session): start over.
            self.compared.clear();
            self.sector_results.clear();
            self.lap_callout_for = None;
        }
        self.tracked_lap = snap.lap;
        let oldest = snap.lap - 1;
        self.compared.retain(|(lap, _)| *lap >= oldest);
        self.sector_results.retain(|(lap, _), _| *lap >= oldest);

        // Every sector of every lap is compared once, when first seen, and the
        // best moves then, whether or not it is spoken. The live list can be
        // spoken from; of the finished lap, only its last sector (the live list
        // shows that one for a single frame, which the coach may not read).
        let lap = live_lap(snap);
        for sector in snap.sectors.iter().filter(|s| s.completed) {
            let key = (lap, sector.sector_num);
            self.compare(key, sector.time_ms, true);
        }
        if let Some(finished) = just_finished(snap) {
            let last = last_sector_num(&finished.sectors);
            for sector in finished.sectors.iter().filter(|s| s.completed) {
                let key = (finished.lap, sector.sector_num);
                self.compare(key, sector.time_ms, Some(sector.sector_num) == last);
            }
        }

        if let Some(lap_ms) = snap.last_lap_ms {
            if lap_ms > 10_000.0 && self.last_lap_seen != Some(lap_ms) {
                self.last_lap_seen = Some(lap_ms);
                let completed_lap = snap.lap.saturating_sub(1).max(1);
                self.lap_callout_for = Some(completed_lap);
                if snap.last_lap_valid {
                    self.pending_lap_plan = Some(wrap_with_radio(
                        settings,
                        self.lap_complete_plan(ctx, settings, completed_lap, lap_ms),
                    ));
                    self.best_lap_ms =
                        Some(self.best_lap_ms.map(|b| b.min(lap_ms)).unwrap_or(lap_ms));
                    self.previous_valid_lap_ms = Some(lap_ms);
                } else if settings.audio_invalid_lap_enabled {
                    self.previous_valid_lap_ms = None;
                    let mut units = vec![
                        SpeechUnit::Clip("lap_invalid".into()),
                        SpeechUnit::Clip("lap".into()),
                    ];
                    push_lap_time_callout(&mut units, completed_lap, lap_ms);
                    self.pending_lap_plan =
                        Some(wrap_with_radio(settings, SpeechPlan::sequence(units)));
                } else {
                    self.previous_valid_lap_ms = None;
                    let mut units = vec![SpeechUnit::Clip("lap".into())];
                    push_lap_time_callout(&mut units, completed_lap, lap_ms);
                    units.push(SpeechUnit::Clip("out_lap".into()));
                    self.pending_lap_plan =
                        Some(wrap_with_radio(settings, SpeechPlan::sequence(units)));
                }
            }
        }
    }

    fn on_tick(&mut self, ctx: &RaceContext<'_>, settings: &AppSettings, out: &mut Vec<Candidate>) {
        if let Some(plan) = &self.pending_lap_plan {
            out.push(Candidate {
                priority: SpeechPriority::PACE,
                plan: plan.clone(),
                mark: if ctx.snap.last_lap_valid {
                    Mark::LapComplete
                } else {
                    Mark::InvalidLap
                },
            });
        }

        let lap_callout_for = self.lap_callout_for;
        self.sector_results
            .retain(|key, _| may_offer(ctx.snap, *key, lap_callout_for));
        if !settings.audio_pace_enabled {
            return;
        }
        if let Some((&(lap, num), result)) = self.sector_results.iter().next() {
            let plan = wrap_with_radio(settings, self.sector_plan(ctx, num, *result));
            out.push(Candidate {
                priority: SpeechPriority::PACE,
                plan,
                mark: Mark::Sector { lap, num },
            });
        }
    }

    fn apply_mark(&mut self, ctx: &RaceContext<'_>, mark: &Mark) {
        match mark {
            Mark::Sector { lap, num } => {
                self.sector_results.remove(&(*lap, *num));
            }
            Mark::LapComplete | Mark::InvalidLap => {
                self.pending_lap_plan = None;
                if let Some(pos) = ctx.snap.player_class_position.or(ctx.snap.player_position) {
                    if pos > 0 {
                        self.last_announced_position = Some(pos);
                    }
                }
            }
            _ => {}
        }
    }

    fn on_session_reset(&mut self) {
        *self = Self::new();
    }
}

impl PaceRule {
    /// Compares a sector with its best the first time it is seen and moves the
    /// best; keeps the result for a callout when `keep`.
    fn compare(&mut self, key: SectorKey, time_ms: Option<f64>, keep: bool) {
        if !self.compared.insert(key) {
            return;
        }
        let Some(ms) = time_ms.filter(|ms| *ms >= 1000.0) else {
            return;
        };
        let num = key.1;
        let prev_best = self.best_sector_ms.get(&num).copied();
        if prev_best.is_none_or(|best| ms < best) {
            self.best_sector_ms.insert(num, ms);
        }
        if keep {
            self.sector_results
                .insert(key, SectorResult { ms, prev_best });
        }
    }

    pub fn lap_complete_gaps(&self, ctx: &RaceContext<'_>) -> (Option<f32>, Option<f32>) {
        (ctx.snap.gap_to_car_ahead_s, ctx.snap.gap_to_car_behind_s)
    }

    pub fn last_announced_position(&self) -> Option<i32> {
        self.last_announced_position
    }

    fn sector_plan(
        &self,
        ctx: &RaceContext<'_>,
        sector_num: i32,
        result: SectorResult,
    ) -> SpeechPlan {
        let mut units = vec![SpeechUnit::Clip("sector".into())];
        push_sector_time_callout(&mut units, sector_num, result.ms);

        // One comparison, with the sector's own best: nothing the first time through.
        let delta = result.prev_best.map(|best| result.ms - best);
        match delta {
            Some(d) if d < 0.0 => units.push(SpeechUnit::Clip("pb_sector".into())),
            Some(d) => push_off_best(&mut units, d, "off_best_sector"),
            None => {}
        }

        // The running lap, only after a new best sector or a first pass, and
        // only when it is up by at least the window.
        let new_or_first = delta.is_none_or(|d| d < 0.0);
        if new_or_first
            && ctx.snap.lap_dist_pct > 0.05
            && ctx
                .snap
                .delta_to_best_ms
                .is_some_and(|d| d <= -PACE_WINDOW_MS)
        {
            units.push(SpeechUnit::Clip("pace_on_pb".into()));
        }

        SpeechPlan::sequence(units)
    }

    fn lap_complete_plan(
        &self,
        ctx: &RaceContext<'_>,
        settings: &AppSettings,
        lap_num: i32,
        lap_ms: f64,
    ) -> SpeechPlan {
        let prev_best = self.best_lap_ms;
        let is_pb = prev_best.is_none_or(|best| lap_ms < best);

        let mut units = vec![SpeechUnit::Clip("lap".into())];
        push_lap_time_callout(&mut units, lap_num, lap_ms);

        // Against the personal best: nothing on the first timed lap.
        if let Some(best) = prev_best {
            if is_pb {
                units.push(SpeechUnit::Clip("pb_new".into()));
            } else {
                push_off_best(&mut units, lap_ms - best, "pace_off_pb_intro");
            }

            // Against the lap before, from the two times the rule holds (iRacing's
            // running delta just after the line belongs to the new lap). Left out
            // when that lap was the best, since the line before already said it.
            if let Some(previous) = self.previous_valid_lap_ms {
                let delta = lap_ms - previous;
                if !is_pb && delta.abs() >= PACE_WINDOW_MS && previous - best >= PACE_WINDOW_MS {
                    push_versus_previous_lap(&mut units, delta);
                }
            }
        }

        if (ctx.session_mode.is_race() || ctx.session_mode.is_qual())
            && settings.audio_position_callouts_enabled
            && chatter_allows_normal(settings)
        {
            if let Some(pos) = ctx.snap.player_class_position.or(ctx.snap.player_position) {
                if let Some(prev) = self.last_announced_position {
                    if pos > 0 && prev > 0 && pos != prev {
                        let clip = if pos < prev {
                            "position_up"
                        } else {
                            "position_down"
                        };
                        units.push(SpeechUnit::Clip(clip.into()));
                        push_uint(&mut units, pos as u32);
                    } else if pos > 0 {
                        push_position(&mut units, pos);
                    }
                } else if pos > 0 {
                    push_position(&mut units, pos);
                }
            }
        }

        if settings.audio_gap_alerts_enabled
            && (ctx.session_mode.is_race()
                || ctx.session_mode.is_qual()
                || chatter_is_verbose(settings))
        {
            if let Some(g) = ctx.snap.gap_to_car_ahead_s.filter(|g| *g >= 0.0) {
                units.push(SpeechUnit::Clip("gap_ahead".into()));
                push_gap_seconds(&mut units, g);
            }
            if let Some(g) = ctx.snap.gap_to_car_behind_s.filter(|g| *g >= 0.0) {
                units.push(SpeechUnit::Clip("gap_behind".into()));
                push_gap_seconds(&mut units, g);
            }
        }

        if ctx.session_mode.is_race()
            && settings.audio_strategy_enabled
            && ctx.snap.fuel_level > 0.0
        {
            let laps_left = estimate_laps_remaining(ctx.snap.fuel_level, ctx.fuel_per_lap);
            push_fuel_status(&mut units, ctx.snap.fuel_level, laps_left);
        }

        SpeechPlan::sequence(units)
    }
}

/// The lap the completed sectors on the live list belong to. Just after the
/// line the live list still shows the finished lap's sectors under the new lap
/// number: then its completed entries are exactly those of `finished_lap`. A
/// list of the running lap can never be (its last sector is not done).
fn live_lap(snap: &LiveSnapshot) -> i32 {
    let completed = |list: &[LiveSectorProgress]| -> Vec<(i32, Option<f64>)> {
        list.iter()
            .filter(|s| s.completed)
            .map(|s| (s.sector_num, s.time_ms))
            .collect()
    };
    match just_finished(snap) {
        Some(f) => {
            let live = completed(&snap.sectors);
            if !live.is_empty() && live == completed(&f.sectors) {
                f.lap
            } else {
                snap.lap
            }
        }
        _ => snap.lap,
    }
}

/// The finished lap on the snapshot, only when it is the lap just ended. One
/// kept from before the lap count went back, or from two or more laps ago, is
/// ignored.
fn just_finished(snap: &LiveSnapshot) -> Option<&LiveFinishedLap> {
    snap.finished_lap.as_ref().filter(|f| f.lap == snap.lap - 1)
}

fn last_sector_num(sectors: &[LiveSectorProgress]) -> Option<i32> {
    sectors.iter().map(|s| s.sector_num).max()
}

/// Whether a kept sector result may still be spoken: while the live list shows
/// it, or, for the last sector of the finished lap, until that lap's lap
/// callout is prepared or the first sector of the next lap is done.
fn may_offer(snap: &LiveSnapshot, (lap, num): SectorKey, lap_callout_for: Option<i32>) -> bool {
    let live = live_lap(snap);
    let shown = live == lap
        && snap
            .sectors
            .iter()
            .any(|s| s.completed && s.sector_num == num);
    if shown {
        return true;
    }
    let Some(finished) = just_finished(snap).filter(|f| f.lap == lap) else {
        return false;
    };
    let first = finished.sectors.iter().map(|s| s.sector_num).min();
    let next_lap_started = snap
        .sectors
        .iter()
        .any(|s| live == lap + 1 && s.completed && Some(s.sector_num) == first);
    last_sector_num(&finished.sectors) == Some(num)
        && lap_callout_for.is_none_or(|done| done < lap)
        && !next_lap_started
}
