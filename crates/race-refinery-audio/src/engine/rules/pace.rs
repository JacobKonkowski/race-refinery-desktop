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
    push_versus_previous_lap, wrap_with_radio,
};
use super::super::rule::Rule;

pub struct PaceRule {
    tracked_lap: i32,
    announced_sectors: HashSet<i32>,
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
            announced_sectors: HashSet::new(),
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
            let previously_announced = self.announced_sectors.clone();
            self.tracked_lap = snap.lap;
            self.announced_sectors.clear();
            for sector in &snap.sectors {
                if sector.completed && previously_announced.contains(&sector.sector_num) {
                    self.announced_sectors.insert(sector.sector_num);
                }
            }
        }

        for sector in &snap.sectors {
            if sector.completed
                && !self.announced_sectors.contains(&sector.sector_num)
                && sector.time_ms.map(|ms| ms < 1000.0).unwrap_or(true)
            {
                self.announced_sectors.insert(sector.sector_num);
            }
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
            if !sector.completed || self.announced_sectors.contains(&sector.sector_num) {
                continue;
            }
            let Some(ms) = sector.time_ms else { continue };
            if ms < 1000.0 {
                continue;
            }
            let prev_best = self.best_sector_ms.get(&sector.sector_num).copied();
            let is_pb = prev_best.map(|b| ms < b - 20.0).unwrap_or(true);
            let plan = wrap_with_radio(
                settings,
                self.sector_plan(ctx, sector.sector_num, ms, prev_best, is_pb),
            );
            out.push(Candidate {
                priority: SpeechPriority::PACE,
                plan,
                mark: Mark::Sector {
                    num: sector.sector_num,
                    is_pb,
                    ms,
                },
            });
            break;
        }
    }

    fn apply_mark(&mut self, ctx: &RaceContext<'_>, mark: &Mark) {
        match mark {
            Mark::Sector { num, is_pb, ms } => {
                if *is_pb {
                    self.best_sector_ms.insert(*num, *ms);
                }
                self.announced_sectors.insert(*num);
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
        ms: f64,
        prev_best: Option<f64>,
        is_pb: bool,
    ) -> SpeechPlan {
        let mut units = vec![SpeechUnit::Clip("sector".into())];
        push_sector_time_callout(&mut units, sector_num, ms);

        // One comparison, with the sector's own best: nothing the first time through.
        if let Some(best) = prev_best {
            if is_pb {
                units.push(SpeechUnit::Clip("pb_sector".into()));
            } else {
                push_off_best(&mut units, ms - best, "off_best_sector");
            }
        }

        // The running lap, only when it is up and this sector did not lose time.
        let sector_slower = !is_pb && prev_best.is_some_and(|b| ms > b + 20.0);
        if !sector_slower
            && ctx.snap.lap_dist_pct > 0.05
            && ctx.snap.delta_to_best_ms.is_some_and(|d| d < -80.0)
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
        let is_pb = prev_best.map(|b| lap_ms < b - 50.0).unwrap_or(true);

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
                if !is_pb && delta.abs() > 80.0 && previous - best >= 50.0 {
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
