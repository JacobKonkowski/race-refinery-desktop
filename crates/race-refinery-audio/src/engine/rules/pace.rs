use std::collections::{HashMap, HashSet};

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

pub struct PaceRule {
    tracked_lap: i32,
    /// Sectors of this pass already compared, so none is compared twice.
    seen_sectors: HashSet<i32>,
    /// Compared sectors not yet spoken.
    sector_results: HashMap<i32, SectorResult>,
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
            seen_sectors: HashSet::new(),
            sector_results: HashMap::new(),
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
        if snap.lap != self.tracked_lap {
            // The first snapshot of a lap can still list the sectors of the lap
            // just finished: those already compared stay so.
            let previously_seen = std::mem::take(&mut self.seen_sectors);
            self.tracked_lap = snap.lap;
            for sector in &snap.sectors {
                if sector.completed && previously_seen.contains(&sector.sector_num) {
                    self.seen_sectors.insert(sector.sector_num);
                }
            }
        }

        // The best moves when a sector is driven, whether or not it is spoken.
        for sector in &snap.sectors {
            let num = sector.sector_num;
            if !sector.completed {
                // A new pass through this sector has begun.
                self.seen_sectors.remove(&num);
                self.sector_results.remove(&num);
                continue;
            }
            if !self.seen_sectors.insert(num) {
                continue;
            }
            let Some(ms) = sector.time_ms.filter(|ms| *ms >= 1000.0) else {
                continue;
            };
            let prev_best = self.best_sector_ms.get(&num).copied();
            if prev_best.is_none_or(|best| ms < best) {
                self.best_sector_ms.insert(num, ms);
            }
            self.sector_results
                .insert(num, SectorResult { ms, prev_best });
        }

        if let Some(lap_ms) = snap.last_lap_ms {
            if lap_ms > 10_000.0 && self.last_lap_seen != Some(lap_ms) {
                self.last_lap_seen = Some(lap_ms);
                let completed_lap = snap.lap.saturating_sub(1).max(1);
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

        if !settings.audio_pace_enabled {
            return;
        }
        for sector in &ctx.snap.sectors {
            if !sector.completed {
                continue;
            }
            let Some(result) = self.sector_results.get(&sector.sector_num) else {
                continue;
            };
            let plan = wrap_with_radio(settings, self.sector_plan(ctx, sector.sector_num, *result));
            out.push(Candidate {
                priority: SpeechPriority::PACE,
                plan,
                mark: Mark::Sector {
                    num: sector.sector_num,
                },
            });
            break;
        }
    }

    fn apply_mark(&mut self, ctx: &RaceContext<'_>, mark: &Mark) {
        match mark {
            Mark::Sector { num } => {
                self.sector_results.remove(num);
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
