mod candidate;
mod context;
pub mod flags;
pub(crate) mod helpers;
mod rule;
pub mod rules;

pub use context::{RaceContext, SessionMeta};
pub use rule::Rule;
pub use rules::RuleSet;

use race_refinery_live::LiveSnapshot;
use race_refinery_settings::AppSettings;

use super::queue::SpeechPriority;
use super::speech::SpeechPlan;
use candidate::pick_highest;

/// Modular iRacing race engineer — replaces the monolithic `CoachEngine`.
pub struct RaceEngine {
    session_key: String,
    session_meta: SessionMeta,
    rules: RuleSet,
}

impl RaceEngine {
    pub fn new() -> Self {
        Self {
            session_key: String::new(),
            session_meta: SessionMeta::default(),
            rules: RuleSet::new(),
        }
    }

    pub fn reset_session(&mut self) {
        self.rules.on_session_reset();
    }

    pub fn set_session_meta(&mut self, meta: SessionMeta) {
        self.session_meta = meta;
    }

    /// Poll for at most one new speech plan; caller enqueues into `SpeechQueue`.
    pub fn poll(
        &mut self,
        snap: &LiveSnapshot,
        settings: &AppSettings,
    ) -> Option<(SpeechPriority, SpeechPlan)> {
        if snap.lap <= 0 && snap.track.is_empty() {
            return None;
        }

        self.maybe_reset_session(snap);
        self.rules.fuel.observe(snap);
        let fuel_per_lap = self.rules.fuel.fuel_per_lap().to_vec();
        let ctx = RaceContext::new(snap, &self.session_meta, &fuel_per_lap);

        self.rules.before_tick(&ctx, settings);

        let mut candidates = self.rules.gather(&ctx, settings);

        let suppressed = snap.on_pit_road || !snap.on_track;
        if suppressed {
            candidates.retain(|c| c.priority >= SpeechPriority::SAFETY);
        }

        let idx = pick_highest(&candidates)?;
        let chosen = candidates.swap_remove(idx);
        self.rules.apply_mark(&ctx, &chosen.mark, settings);
        self.rules.after_tick(&ctx);

        Some((chosen.priority, chosen.plan))
    }

    fn maybe_reset_session(&mut self, snap: &LiveSnapshot) {
        let key = format!("{}|{}", snap.track, snap.session_type);
        if self.session_key.is_empty() {
            self.session_key = key;
            return;
        }
        if key != self.session_key {
            self.reset_session();
            self.session_key = key;
        }
    }
}

impl Default for RaceEngine {
    fn default() -> Self {
        Self::new()
    }
}

pub type CoachEngine = RaceEngine;

#[cfg(test)]
mod tests {
    use super::*;
    use race_refinery_live::PackState;
    use race_refinery_settings::AppSettings;

    fn settings() -> AppSettings {
        AppSettings::default()
    }

    fn base_snapshot() -> LiveSnapshot {
        LiveSnapshot {
            track: "Test Track".into(),
            session_type: "Race".into(),
            lap: 1,
            on_track: true,
            ..Default::default()
        }
    }

    fn clip_key(plan: &SpeechPlan) -> Option<&str> {
        match plan {
            SpeechPlan::Clip(k) => Some(k.as_str()),
            _ => None,
        }
    }

    #[test]
    fn intro_spoken_first() {
        let mut engine = RaceEngine::new();
        let plan = engine.poll(&base_snapshot(), &settings());
        assert!(plan.is_some());
        assert!(plan.unwrap().1.display_text().contains("[intro_online]"));
    }

    #[test]
    fn red_flag_beats_pack_alert() {
        let mut engine = RaceEngine::new();
        engine.poll(&base_snapshot(), &settings());

        let mut snap = base_snapshot();
        snap.session_flags = flags::RED;
        snap.pack_state = PackState::ThreeWide;
        let plan = engine.poll(&snap, &settings()).unwrap();
        assert!(matches!(plan.1, SpeechPlan::Clip(k) if k == "flag_red"));
    }

    #[test]
    fn pack_alert_suppressed_in_pits() {
        let mut engine = RaceEngine::new();
        engine.poll(&base_snapshot(), &settings());

        let mut snap = base_snapshot();
        snap.pack_state = PackState::CarLeft;
        snap.on_pit_road = true;
        assert!(engine.poll(&snap, &settings()).is_none());
    }

    #[test]
    fn incident_increase_announced() {
        let mut engine = RaceEngine::new();
        engine.poll(&base_snapshot(), &settings());

        let mut snap = base_snapshot();
        snap.incident_count = 4;
        let plan = engine.poll(&snap, &settings()).unwrap();
        assert!(plan.1.display_text().contains("4"));
    }

    #[test]
    fn session_reset_on_track_change() {
        let mut engine = RaceEngine::new();
        let intro = engine.poll(&base_snapshot(), &settings());
        assert!(intro.is_some());

        let mut snap = base_snapshot();
        snap.track = "Other Track".into();
        let intro2 = engine.poll(&snap, &settings());
        assert!(intro2.is_some());
        assert!(intro2.unwrap().1.display_text().contains("[intro_online]"));
    }

    #[test]
    fn fuel_per_lap_recorded_at_the_line() {
        let mut engine = RaceEngine::new();
        let s = settings();
        let mut snap = base_snapshot();
        // Joined mid-lap: lap 1 is partial and must not count.
        for (lap, fuel) in [(1, 40.0), (2, 39.0), (2, 38.0), (3, 36.5), (4, 34.0)] {
            snap.lap = lap;
            snap.fuel_level = fuel;
            engine.poll(&snap, &s);
        }
        assert_eq!(engine.rules.fuel.fuel_per_lap(), [2.5, 2.5]);
    }

    #[test]
    fn pit_laps_do_not_count_towards_fuel_per_lap() {
        let mut engine = RaceEngine::new();
        let s = settings();
        let mut snap = base_snapshot();
        for (lap, fuel, pit) in [
            (1, 40.0, false),
            (2, 38.0, false),
            (2, 37.0, true),
            (3, 36.0, false),
            (4, 33.5, false),
        ] {
            snap.lap = lap;
            snap.fuel_level = fuel;
            snap.on_pit_road = pit;
            engine.poll(&snap, &s);
        }
        assert_eq!(engine.rules.fuel.fuel_per_lap(), [2.5]);
    }

    #[test]
    fn race_fuel_muted_in_practice() {
        let mut engine = RaceEngine::new();
        engine.rules.fuel.fuel_per_lap = vec![2.0];
        let mut snap = base_snapshot();
        snap.session_type = "Practice".into();
        snap.session_laps_remain = Some(10);
        snap.fuel_level = 5.0;
        engine.poll(&snap, &settings());
        let plan = engine.poll(&snap, &settings());
        assert!(plan.is_none() || !plan.unwrap().1.display_text().contains("fuel_short"));
    }

    #[test]
    fn pack_clear_after_car_left() {
        let mut engine = RaceEngine::new();
        let s = settings();
        let mut snap = base_snapshot();
        engine.poll(&snap, &s);
        snap.pack_state = PackState::CarLeft;
        assert_eq!(
            clip_key(&engine.poll(&snap, &s).unwrap().1),
            Some("pack_car_left")
        );
        snap.pack_state = PackState::Clear;
        assert_eq!(
            clip_key(&engine.poll(&snap, &s).unwrap().1),
            Some("pack_clear_left")
        );
    }

    #[test]
    fn pack_clear_after_three_wide() {
        let mut engine = RaceEngine::new();
        let s = settings();
        let mut snap = base_snapshot();
        engine.poll(&snap, &s);
        snap.pack_state = PackState::ThreeWide;
        engine.poll(&snap, &s);
        snap.pack_state = PackState::Clear;
        assert_eq!(
            clip_key(&engine.poll(&snap, &s).unwrap().1),
            Some("pack_clear")
        );
    }

    #[test]
    fn pack_traffic_immediate_after_clear() {
        let mut engine = RaceEngine::new();
        let s = settings();
        let mut snap = base_snapshot();
        engine.poll(&snap, &s);
        snap.pack_state = PackState::CarLeft;
        engine.poll(&snap, &s);
        snap.pack_state = PackState::Clear;
        engine.poll(&snap, &s);
        snap.pack_state = PackState::CarLeft;
        assert_eq!(
            clip_key(&engine.poll(&snap, &s).unwrap().1),
            Some("pack_car_left")
        );
    }

    #[test]
    fn pack_clear_requires_pack_alerts() {
        let mut engine = RaceEngine::new();
        let mut s = settings();
        let mut snap = base_snapshot();
        engine.poll(&snap, &s);
        snap.pack_state = PackState::CarLeft;
        engine.poll(&snap, &s);
        snap.pack_state = PackState::Clear;
        s.audio_pack_alerts_enabled = false;
        assert!(engine.poll(&snap, &s).is_none());
    }

    #[test]
    fn pack_clear_suppressed_in_pits() {
        let mut engine = RaceEngine::new();
        let s = settings();
        let mut snap = base_snapshot();
        engine.poll(&snap, &s);
        snap.pack_state = PackState::CarLeft;
        engine.poll(&snap, &s);
        snap.pack_state = PackState::Clear;
        snap.on_pit_road = true;
        assert!(engine.poll(&snap, &s).is_none());
    }

    // --- Lap and sector callouts ---------------------------------------------

    /// Polls until the engine speaks (it may first hold a tick), returning the
    /// clip keys of what it said.
    fn speak(engine: &mut RaceEngine, snap: &LiveSnapshot, s: &AppSettings) -> Vec<String> {
        for _ in 0..4 {
            if let Some((_, plan)) = engine.poll(snap, s) {
                let keys = plan.clip_keys();
                assert_deltas_are_labelled(&keys);
                return keys;
            }
        }
        panic!("nothing spoken");
    }

    /// `pace_off_pb_intro` and `off_best_sector` only ever follow a number.
    fn assert_deltas_are_labelled(keys: &[String]) {
        for (i, key) in keys.iter().enumerate() {
            if key == "pace_off_pb_intro" || key == "off_best_sector" {
                let before = i.checked_sub(1).map(|j| keys[j].as_str());
                assert!(
                    matches!(before, Some("tenth" | "tenths" | "second" | "seconds")),
                    "{key} not after a number: {keys:?}"
                );
            }
        }
    }

    fn keys_of(build: impl FnOnce(&mut Vec<super::super::speech::SpeechUnit>)) -> Vec<String> {
        let mut units = Vec::new();
        build(&mut units);
        SpeechPlan::sequence(units).clip_keys()
    }

    fn lap_line(lap: i32, ms: f64, rest: &[&str]) -> Vec<String> {
        let mut keys = keys_of(|u| {
            u.push(super::super::speech::SpeechUnit::Clip("lap".into()));
            super::super::phrasing::push_lap_time_callout(u, lap, ms);
        });
        keys.extend(rest.iter().map(|k| k.to_string()));
        keys
    }

    fn sector_line(num: i32, ms: f64, rest: &[&str]) -> Vec<String> {
        let mut keys = keys_of(|u| {
            u.push(super::super::speech::SpeechUnit::Clip("sector".into()));
            super::super::phrasing::push_sector_time_callout(u, num, ms);
        });
        keys.extend(rest.iter().map(|k| k.to_string()));
        keys
    }

    /// Engine past its intro, with a snapshot ready for laps.
    fn engine_on_track(session_type: &str) -> (RaceEngine, LiveSnapshot) {
        let mut engine = RaceEngine::new();
        let mut snap = base_snapshot();
        snap.session_type = session_type.into();
        speak(&mut engine, &snap, &settings());
        (engine, snap)
    }

    /// Crosses the line finishing lap `snap.lap` in `ms`; returns what is said.
    fn finish_lap(
        engine: &mut RaceEngine,
        snap: &mut LiveSnapshot,
        ms: f64,
        valid: bool,
    ) -> Vec<String> {
        snap.lap += 1;
        snap.last_lap_ms = Some(ms);
        snap.last_lap_valid = valid;
        snap.sectors.clear();
        speak(engine, snap, &settings())
    }

    #[test]
    fn first_timed_lap_has_no_comparison() {
        let (mut e, mut snap) = engine_on_track("Race");
        assert_eq!(
            finish_lap(&mut e, &mut snap, 90_000.0, true),
            lap_line(1, 90_000.0, &[])
        );
    }

    #[test]
    fn personal_best_lap() {
        let (mut e, mut snap) = engine_on_track("Race");
        finish_lap(&mut e, &mut snap, 90_000.0, true);
        assert_eq!(
            finish_lap(&mut e, &mut snap, 89_500.0, true),
            lap_line(2, 89_500.0, &["pb_new"])
        );
    }

    #[test]
    fn lap_before_was_the_best_gives_no_previous_lap_line() {
        let (mut e, mut snap) = engine_on_track("Race");
        finish_lap(&mut e, &mut snap, 90_000.0, true);
        finish_lap(&mut e, &mut snap, 89_500.0, true);
        assert_eq!(
            finish_lap(&mut e, &mut snap, 89_800.0, true),
            lap_line(3, 89_800.0, &["n3", "tenths", "pace_off_pb_intro"])
        );
    }

    #[test]
    fn lap_slower_than_best_and_than_the_lap_before() {
        let (mut e, mut snap) = engine_on_track("Race");
        finish_lap(&mut e, &mut snap, 89_500.0, true);
        finish_lap(&mut e, &mut snap, 89_800.0, true);
        assert_eq!(
            finish_lap(&mut e, &mut snap, 89_900.0, true),
            lap_line(
                3,
                89_900.0,
                &[
                    "n4",
                    "tenths",
                    "pace_off_pb_intro",
                    "n1",
                    "tenth",
                    "slower",
                    "versus_previous_lap"
                ]
            )
        );
    }

    #[test]
    fn lap_off_best_but_faster_than_the_lap_before() {
        let (mut e, mut snap) = engine_on_track("Race");
        finish_lap(&mut e, &mut snap, 89_500.0, true);
        finish_lap(&mut e, &mut snap, 91_100.0, true);
        assert_eq!(
            finish_lap(&mut e, &mut snap, 90_000.0, true),
            lap_line(
                3,
                90_000.0,
                &[
                    "n5",
                    "tenths",
                    "pace_off_pb_intro",
                    "n1",
                    "point",
                    "n1",
                    "seconds",
                    "faster",
                    "versus_previous_lap"
                ]
            )
        );
    }

    #[test]
    fn previous_lap_line_needs_50_ms() {
        let (mut e, mut snap) = engine_on_track("Race");
        finish_lap(&mut e, &mut snap, 89_500.0, true);
        finish_lap(&mut e, &mut snap, 90_000.0, true);
        assert_eq!(
            finish_lap(&mut e, &mut snap, 90_049.0, true),
            lap_line(3, 90_049.0, &["n5", "tenths", "pace_off_pb_intro"])
        );

        let (mut e, mut snap) = engine_on_track("Race");
        finish_lap(&mut e, &mut snap, 89_500.0, true);
        finish_lap(&mut e, &mut snap, 90_000.0, true);
        assert_eq!(
            finish_lap(&mut e, &mut snap, 90_050.0, true),
            lap_line(
                3,
                90_050.0,
                &[
                    "n6",
                    "tenths",
                    "pace_off_pb_intro",
                    "n1",
                    "tenth",
                    "slower",
                    "versus_previous_lap"
                ]
            )
        );
    }

    /// What is said for a lap `delta` ms off a best of 89.5 s. An invalid lap
    /// comes between, since the coach spots a lap by the lap time changing; it
    /// leaves the best as it was and adds no previous-lap line.
    fn lap_against_best(delta: f64) -> Vec<String> {
        let (mut e, mut snap) = engine_on_track("Race");
        finish_lap(&mut e, &mut snap, 89_500.0, true);
        finish_lap(&mut e, &mut snap, 95_000.0, false);
        finish_lap(&mut e, &mut snap, 89_500.0 + delta, true)
    }

    #[test]
    fn lap_window_edges() {
        assert_eq!(lap_against_best(-1.0), lap_line(3, 89_499.0, &["pb_new"]));
        assert_eq!(
            lap_against_best(0.0),
            lap_line(3, 89_500.0, &["pace_matching_best"])
        );
        assert_eq!(
            lap_against_best(49.0),
            lap_line(3, 89_549.0, &["pace_matching_best"])
        );
        assert_eq!(
            lap_against_best(50.0),
            lap_line(3, 89_550.0, &["n1", "tenth", "pace_off_pb_intro"])
        );
    }

    #[test]
    fn a_lap_1_ms_faster_is_the_new_best() {
        let (mut e, mut snap) = engine_on_track("Race");
        finish_lap(&mut e, &mut snap, 89_500.0, true);
        assert_eq!(
            finish_lap(&mut e, &mut snap, 89_499.0, true),
            lap_line(2, 89_499.0, &["pb_new"])
        );
        finish_lap(&mut e, &mut snap, 95_000.0, false);
        assert_eq!(
            finish_lap(&mut e, &mut snap, 89_499.0, true),
            lap_line(4, 89_499.0, &["pace_matching_best"])
        );
    }

    #[test]
    fn lap_after_an_invalid_lap_has_no_previous_lap_line() {
        let (mut e, mut snap) = engine_on_track("Race");
        finish_lap(&mut e, &mut snap, 89_500.0, true);
        finish_lap(&mut e, &mut snap, 90_500.0, true);
        let invalid = finish_lap(&mut e, &mut snap, 95_000.0, false);
        assert_eq!(invalid.first().map(String::as_str), Some("lap_invalid"));
        assert_eq!(
            finish_lap(&mut e, &mut snap, 90_000.0, true),
            lap_line(4, 90_000.0, &["n5", "tenths", "pace_off_pb_intro"])
        );
    }

    #[test]
    fn near_equal_lap_is_matching_best() {
        let (mut e, mut snap) = engine_on_track("Race");
        finish_lap(&mut e, &mut snap, 89_500.0, true);
        assert_eq!(
            finish_lap(&mut e, &mut snap, 89_530.0, true),
            lap_line(2, 89_530.0, &["pace_matching_best"])
        );
    }

    #[test]
    fn qualifying_lap_has_no_session_best_delta() {
        let (mut e, mut snap) = engine_on_track("Qualifying");
        snap.delta_to_session_best_ms = Some(400.0);
        snap.delta_to_last_ms = Some(-900.0);
        finish_lap(&mut e, &mut snap, 89_500.0, true);
        let keys = finish_lap(&mut e, &mut snap, 89_900.0, true);
        assert_eq!(
            keys,
            lap_line(2, 89_900.0, &["n4", "tenths", "pace_off_pb_intro"])
        );
        assert!(!keys.iter().any(|k| k == "off_session_best"));
    }

    #[test]
    fn verbose_practice_lap_has_no_session_best_delta() {
        let mut s = settings();
        s.audio_coach_chatter_level = race_refinery_settings::ChatterLevel::Verbose;
        let mut e = RaceEngine::new();
        let mut snap = base_snapshot();
        snap.session_type = "Practice".into();
        snap.delta_to_session_best_ms = Some(400.0);
        speak(&mut e, &snap, &s);
        for (lap, ms) in [(2, 89_500.0), (3, 89_900.0)] {
            snap.lap = lap;
            snap.last_lap_ms = Some(ms);
            snap.last_lap_valid = true;
            let keys = speak(&mut e, &snap, &s);
            assert!(!keys.iter().any(|k| k == "off_session_best"), "{keys:?}");
        }
    }

    /// Completes sector 1 on lap `lap` in `ms` (after a tick with it not yet done).
    fn finish_sector(
        engine: &mut RaceEngine,
        snap: &mut LiveSnapshot,
        lap: i32,
        ms: f64,
    ) -> Vec<String> {
        snap.lap = lap;
        snap.sectors = vec![Default::default()];
        snap.sectors[0].sector_num = 1;
        engine.poll(snap, &settings());
        snap.sectors[0].time_ms = Some(ms);
        snap.sectors[0].completed = true;
        speak(engine, snap, &settings())
    }

    #[test]
    fn sector_callouts_compare_with_the_best_sector_only() {
        let (mut e, mut snap) = engine_on_track("Practice");
        // Ignored on all but the running-lap line.
        snap.delta_to_session_best_ms = Some(500.0);
        snap.delta_to_best_ms = Some(300.0);
        snap.lap_dist_pct = 0.3;

        assert_eq!(
            finish_sector(&mut e, &mut snap, 2, 31_420.0),
            sector_line(1, 31_420.0, &[])
        );
        assert_eq!(
            finish_sector(&mut e, &mut snap, 3, 31_000.0),
            sector_line(1, 31_000.0, &["pb_sector"])
        );
        assert_eq!(
            finish_sector(&mut e, &mut snap, 4, 31_030.0),
            sector_line(1, 31_030.0, &["pace_matching_best"])
        );
        assert_eq!(
            finish_sector(&mut e, &mut snap, 5, 31_200.0),
            sector_line(1, 31_200.0, &["n2", "tenths", "off_best_sector"])
        );
    }

    #[test]
    fn sector_says_on_pb_pace_only_when_the_lap_is_up_and_the_sector_was_not_slower() {
        let (mut e, mut snap) = engine_on_track("Race");
        snap.delta_to_best_ms = Some(-200.0);
        snap.lap_dist_pct = 0.3;
        assert_eq!(
            finish_sector(&mut e, &mut snap, 2, 31_000.0),
            sector_line(1, 31_000.0, &["pace_on_pb"])
        );
        assert_eq!(
            finish_sector(&mut e, &mut snap, 3, 30_800.0),
            sector_line(1, 30_800.0, &["pb_sector", "pace_on_pb"])
        );
        assert_eq!(
            finish_sector(&mut e, &mut snap, 4, 31_300.0),
            sector_line(1, 31_300.0, &["n5", "tenths", "off_best_sector"])
        );
        snap.delta_to_best_ms = Some(-49.0);
        assert_eq!(
            finish_sector(&mut e, &mut snap, 5, 30_700.0),
            sector_line(1, 30_700.0, &["pb_sector"])
        );
        snap.delta_to_best_ms = Some(-50.0);
        assert_eq!(
            finish_sector(&mut e, &mut snap, 6, 30_600.0),
            sector_line(1, 30_600.0, &["pb_sector", "pace_on_pb"])
        );
    }

    /// What is said for sector 1 `delta` ms off a best of 31 s.
    fn sector_against_best(delta: f64) -> Vec<String> {
        let (mut e, mut snap) = engine_on_track("Practice");
        snap.lap_dist_pct = 0.3;
        finish_sector(&mut e, &mut snap, 2, 31_000.0);
        finish_sector(&mut e, &mut snap, 3, 31_000.0 + delta)
    }

    #[test]
    fn sector_window_edges() {
        assert_eq!(
            sector_against_best(-1.0),
            sector_line(1, 30_999.0, &["pb_sector"])
        );
        assert_eq!(
            sector_against_best(0.0),
            sector_line(1, 31_000.0, &["pace_matching_best"])
        );
        assert_eq!(
            sector_against_best(49.0),
            sector_line(1, 31_049.0, &["pace_matching_best"])
        );
        assert_eq!(
            sector_against_best(50.0),
            sector_line(1, 31_050.0, &["n1", "tenth", "off_best_sector"])
        );
    }

    #[test]
    fn a_sector_1_ms_faster_is_the_new_best() {
        let (mut e, mut snap) = engine_on_track("Practice");
        snap.lap_dist_pct = 0.3;
        finish_sector(&mut e, &mut snap, 2, 31_000.0);
        assert_eq!(
            finish_sector(&mut e, &mut snap, 3, 30_999.0),
            sector_line(1, 30_999.0, &["pb_sector"])
        );
        assert_eq!(
            finish_sector(&mut e, &mut snap, 4, 30_999.0),
            sector_line(1, 30_999.0, &["pace_matching_best"])
        );
    }

    #[test]
    fn on_pb_pace_only_after_a_new_best_or_a_first_pass() {
        let (mut e, mut snap) = engine_on_track("Race");
        snap.delta_to_best_ms = Some(-300.0);
        snap.lap_dist_pct = 0.3;
        // First pass, lap up.
        assert_eq!(
            finish_sector(&mut e, &mut snap, 2, 31_000.0),
            sector_line(1, 31_000.0, &["pace_on_pb"])
        );
        // Matching, lap up: not said.
        assert_eq!(
            finish_sector(&mut e, &mut snap, 3, 31_020.0),
            sector_line(1, 31_020.0, &["pace_matching_best"])
        );
        // First pass with the lap only 49 ms up: not said.
        let (mut e, mut snap) = engine_on_track("Race");
        snap.delta_to_best_ms = Some(-49.0);
        snap.lap_dist_pct = 0.3;
        assert_eq!(
            finish_sector(&mut e, &mut snap, 2, 31_000.0),
            sector_line(1, 31_000.0, &[])
        );
    }

    /// The best sector moves when the sector is driven, even if its callout
    /// never wins a tick (here the car is on pit road, so it is held back
    /// until the sector is driven again).
    #[test]
    fn best_sector_moves_when_driven_not_when_spoken() {
        let (mut e, mut snap) = engine_on_track("Practice");
        snap.lap_dist_pct = 0.3;
        finish_sector(&mut e, &mut snap, 2, 31_000.0);

        snap.lap = 3;
        snap.sectors = vec![Default::default()];
        snap.sectors[0].sector_num = 1;
        e.poll(&snap, &settings());
        snap.on_pit_road = true;
        snap.sectors[0].time_ms = Some(30_800.0);
        snap.sectors[0].completed = true;
        for _ in 0..8 {
            assert!(e.poll(&snap, &settings()).is_none());
        }
        snap.on_pit_road = false;

        assert_eq!(
            finish_sector(&mut e, &mut snap, 4, 30_800.0),
            sector_line(1, 30_800.0, &["pace_matching_best"])
        );
        assert_eq!(
            finish_sector(&mut e, &mut snap, 5, 31_000.0),
            sector_line(1, 31_000.0, &["n2", "tenths", "off_best_sector"])
        );
    }

    /// Over many lap and sector times, an off-best clip only ever follows a
    /// number (`speak` checks every plan).
    #[test]
    fn off_best_clips_are_only_suffixes() {
        let (mut e, mut snap) = engine_on_track("Qualifying");
        snap.delta_to_session_best_ms = Some(700.0);
        snap.lap_dist_pct = 0.5;
        for (i, ms) in [
            90_000.0, 91_200.0, 89_800.0, 90_400.0, 90_420.0, 93_000.0, 89_000.0,
        ]
        .into_iter()
        .enumerate()
        {
            snap.delta_to_best_ms = Some(if i % 2 == 0 { 250.0 } else { -250.0 });
            let keys = finish_lap(&mut e, &mut snap, ms, true);
            assert!(!keys.iter().any(|k| k == "off_session_best"));
            let lap = snap.lap;
            finish_sector(&mut e, &mut snap, lap, ms / 3.0);
        }
    }

    // --- The finished lap's sectors ------------------------------------------

    use race_refinery_live::{LiveFinishedLap, LiveSectorProgress};

    /// A three-sector list; `None` for a sector not done.
    fn three(times: [Option<f64>; 3]) -> Vec<LiveSectorProgress> {
        times
            .iter()
            .enumerate()
            .map(|(i, t)| LiveSectorProgress {
                sector_num: i as i32 + 1,
                time_ms: *t,
                completed: t.is_some(),
            })
            .collect()
    }

    fn finished(lap: i32, times: [f64; 3]) -> Option<LiveFinishedLap> {
        Some(LiveFinishedLap {
            lap,
            sectors: three(times.map(Some)),
        })
    }

    /// Drives S1 and S2 of `lap` on the live list, saying each.
    fn drive_s1_s2(e: &mut RaceEngine, snap: &mut LiveSnapshot, lap: i32, s1: f64, s2: f64) {
        snap.lap = lap;
        snap.sectors = three([None, None, None]);
        e.poll(snap, &settings());
        snap.sectors = three([Some(s1), None, None]);
        speak(e, snap, &settings());
        snap.sectors = three([Some(s1), Some(s2), None]);
        speak(e, snap, &settings());
    }

    /// The live list of a new lap, nothing done, with the lap before kept.
    fn new_lap(snap: &mut LiveSnapshot, lap: i32, before: [f64; 3]) {
        snap.lap = lap;
        snap.sectors = three([None, None, None]);
        snap.finished_lap = finished(lap - 1, before);
    }

    fn quiet(e: &mut RaceEngine, snap: &LiveSnapshot) {
        for _ in 0..6 {
            if let Some((_, plan)) = e.poll(snap, &settings()) {
                panic!("said {:?}", plan.clip_keys());
            }
        }
    }

    #[test]
    fn last_sector_is_read_from_the_finished_lap() {
        let (mut e, mut snap) = engine_on_track("Practice");
        drive_s1_s2(&mut e, &mut snap, 1, 31_000.0, 32_000.0);
        // The lap-change snapshot is never read.
        new_lap(&mut snap, 2, [31_000.0, 32_000.0, 27_000.0]);
        assert_eq!(
            speak(&mut e, &snap, &settings()),
            sector_line(3, 27_000.0, &[])
        );
        drive_s1_s2(&mut e, &mut snap, 2, 31_000.0, 32_000.0);
        new_lap(&mut snap, 3, [31_000.0, 32_000.0, 26_800.0]);
        assert_eq!(
            speak(&mut e, &snap, &settings()),
            sector_line(3, 26_800.0, &["pb_sector"])
        );
        // The best moved: the same time again is matching.
        drive_s1_s2(&mut e, &mut snap, 3, 31_000.0, 32_000.0);
        new_lap(&mut snap, 4, [31_000.0, 32_000.0, 26_800.0]);
        assert_eq!(
            speak(&mut e, &snap, &settings()),
            sector_line(3, 26_800.0, &["pace_matching_best"])
        );
    }

    #[test]
    fn lap_change_snapshot_and_finished_lap_compare_once() {
        let (mut e, mut snap) = engine_on_track("Practice");
        drive_s1_s2(&mut e, &mut snap, 1, 31_000.0, 32_000.0);
        new_lap(&mut snap, 2, [31_000.0, 32_000.0, 27_000.0]);
        speak(&mut e, &snap, &settings());
        drive_s1_s2(&mut e, &mut snap, 2, 31_000.0, 32_000.0);

        // The lap-change snapshot: lap 2's sectors on the live list under lap 3.
        let lap2 = [31_000.0, 32_000.0, 26_800.0];
        snap.lap = 3;
        snap.sectors = three(lap2.map(Some));
        snap.finished_lap = finished(2, lap2);
        assert_eq!(
            speak(&mut e, &snap, &settings()),
            sector_line(3, 26_800.0, &["pb_sector"])
        );
        new_lap(&mut snap, 3, lap2);
        quiet(&mut e, &snap);
    }

    #[test]
    fn a_sector_missed_at_the_line_moves_the_best_silently() {
        let (mut e, mut snap) = engine_on_track("Practice");
        drive_s1_s2(&mut e, &mut snap, 1, 31_000.0, 32_000.0);
        new_lap(&mut snap, 2, [31_000.0, 32_000.0, 27_000.0]);
        speak(&mut e, &snap, &settings());

        // Lap 2: S1 is said; S2 completes and the lap ends between two polls.
        snap.lap = 2;
        snap.sectors = three([None, None, None]);
        e.poll(&snap, &settings());
        snap.sectors = three([Some(31_000.0), None, None]);
        speak(&mut e, &snap, &settings());
        new_lap(&mut snap, 3, [31_000.0, 31_500.0, 27_000.0]);
        // Only the last sector is said.
        assert_eq!(
            speak(&mut e, &snap, &settings()),
            sector_line(3, 27_000.0, &["pace_matching_best"])
        );
        quiet(&mut e, &snap);

        // S2's best moved to 31.5.
        snap.sectors = three([Some(31_000.0), None, None]);
        speak(&mut e, &snap, &settings());
        snap.sectors = three([Some(31_000.0), Some(31_500.0), None]);
        assert_eq!(
            speak(&mut e, &snap, &settings()),
            sector_line(2, 31_500.0, &["pace_matching_best"])
        );
    }

    #[test]
    fn last_sector_is_not_offered_once_the_lap_callout_is_prepared() {
        let (mut e, mut snap) = engine_on_track("Practice");
        drive_s1_s2(&mut e, &mut snap, 1, 31_000.0, 32_000.0);
        new_lap(&mut snap, 2, [31_000.0, 32_000.0, 27_000.0]);
        snap.last_lap_ms = Some(90_000.0);
        snap.last_lap_valid = true;
        assert_eq!(
            speak(&mut e, &snap, &settings()),
            lap_line(1, 90_000.0, &[])
        );
        quiet(&mut e, &snap);
    }

    #[test]
    fn last_sector_is_not_offered_once_the_next_lap_s1_is_done() {
        let (mut e, mut snap) = engine_on_track("Practice");
        drive_s1_s2(&mut e, &mut snap, 1, 31_000.0, 32_000.0);
        // On pit road, so the last sector is not said before S1 of lap 2.
        new_lap(&mut snap, 2, [31_000.0, 32_000.0, 27_000.0]);
        snap.on_pit_road = true;
        quiet(&mut e, &snap);
        snap.on_pit_road = false;
        snap.sectors = three([Some(30_900.0), None, None]);
        assert_eq!(
            speak(&mut e, &snap, &settings()),
            sector_line(1, 30_900.0, &["pb_sector"])
        );
        quiet(&mut e, &snap);
    }

    /// A new session on the same track: the lap count goes back and the
    /// snapshot still carries the last lap of the session before.
    #[test]
    fn finished_lap_from_before_the_lap_count_went_back_is_ignored() {
        let (mut e, mut snap) = engine_on_track("Practice");
        drive_s1_s2(&mut e, &mut snap, 1, 31_000.0, 32_000.0);
        new_lap(&mut snap, 2, [31_000.0, 32_000.0, 27_000.0]);
        speak(&mut e, &snap, &settings());
        drive_s1_s2(&mut e, &mut snap, 2, 31_000.0, 32_000.0);
        new_lap(&mut snap, 3, [31_000.0, 32_000.0, 27_000.0]);
        speak(&mut e, &snap, &settings());

        let old = snap.finished_lap.clone();
        snap.lap = 0;
        snap.sectors = three([None, None, None]);
        snap.finished_lap = old.clone();
        quiet(&mut e, &snap);
        snap.lap = 1;
        quiet(&mut e, &snap);
    }

    #[test]
    fn finished_lap_older_than_the_lap_before_is_ignored() {
        let (mut e, mut snap) = engine_on_track("Practice");
        drive_s1_s2(&mut e, &mut snap, 1, 31_000.0, 32_000.0);
        new_lap(&mut snap, 2, [31_000.0, 32_000.0, 27_000.0]);
        speak(&mut e, &snap, &settings());

        snap.lap = 5;
        snap.sectors = three([None, None, None]);
        snap.finished_lap = finished(3, [31_000.0, 32_000.0, 26_800.0]);
        quiet(&mut e, &snap);
        quiet(&mut e, &snap);
    }
}
