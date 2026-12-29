use std::time::{Duration, Instant};

use race_refinery_settings::AppSettings;

use super::super::super::queue::SpeechPriority;
use super::super::super::speech::SpeechPlan;
use super::super::candidate::{Candidate, Mark};
use super::super::context::RaceContext;
use super::super::flags;
use super::super::helpers::wrap_with_radio;
use super::super::rule::Rule;

const FLAG_DEBOUNCE: Duration = Duration::from_millis(800);

const YELLOWS: u32 = flags::YELLOW | flags::YELLOW_WAVING;
const GREENS: u32 = flags::GREEN | flags::GREEN_HELD;

pub struct FlagsRule {
    /// Flags already said (or showing at the baseline) that have not cleared since.
    last_flags: u32,
    /// The flag last offered as a candidate, with the flags its line already covers.
    offered: u32,
    baseline_set: bool,
    last_flag_spoken: Option<Instant>,
}

impl FlagsRule {
    pub fn new() -> Self {
        Self {
            last_flags: 0,
            offered: 0,
            baseline_set: false,
            last_flag_spoken: None,
        }
    }
}

impl Default for FlagsRule {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FlagsRule {
    fn id(&self) -> &'static str {
        "flags"
    }

    fn before_tick(&mut self, ctx: &RaceContext<'_>, _settings: &AppSettings) {
        if !self.baseline_set {
            self.last_flags = ctx.snap.session_flags;
            self.baseline_set = true;
        }
        // Forget flags that cleared, so the next time one waves it is new again.
        self.last_flags &= ctx.snap.session_flags;
    }

    fn on_tick(&mut self, ctx: &RaceContext<'_>, settings: &AppSettings, out: &mut Vec<Candidate>) {
        if !settings.audio_flags_enabled || !self.baseline_set {
            return;
        }
        if self
            .last_flag_spoken
            .map(|t| t.elapsed() < FLAG_DEBOUNCE)
            .unwrap_or(false)
        {
            return;
        }

        let cur = ctx.snap.session_flags;
        let newly_set = |mask: u32| (cur & mask) != 0 && (self.last_flags & mask) == 0;

        let alert = if newly_set(flags::RED) {
            Some((SpeechPriority::CRITICAL, "flag_red", flags::RED))
        } else if newly_set(flags::CHECKERED) {
            Some((SpeechPriority::CRITICAL, "flag_checkered", flags::CHECKERED))
        } else if newly_set(flags::DISQUALIFY) {
            Some((
                SpeechPriority::CRITICAL,
                "flag_disqualified",
                flags::DISQUALIFY | flags::BLACK | flags::FURLED,
            ))
        } else if newly_set(flags::BLACK) {
            Some((
                SpeechPriority::CRITICAL,
                "flag_black",
                flags::BLACK | flags::FURLED,
            ))
        } else if newly_set(flags::REPAIR) {
            Some((SpeechPriority::CRITICAL, "flag_meatball", flags::REPAIR))
        } else if newly_set(flags::YELLOW_WAVING) {
            Some((SpeechPriority::SAFETY, "flag_yellow_waving", YELLOWS))
        } else if newly_set(flags::YELLOW) {
            Some((SpeechPriority::SAFETY, "flag_yellow", YELLOWS))
        } else if newly_set(flags::FURLED) {
            Some((SpeechPriority::SAFETY, "flag_black_warning", flags::FURLED))
        } else if newly_set(flags::DEBRIS) {
            Some((SpeechPriority::SAFETY, "flag_debris", flags::DEBRIS))
        } else if newly_set(flags::BLUE) {
            Some((SpeechPriority::SAFETY, "flag_blue", flags::BLUE))
        } else if newly_set(flags::GREEN) || newly_set(flags::GREEN_HELD) {
            Some((SpeechPriority::SAFETY, "flag_green", GREENS))
        } else if newly_set(flags::WHITE) {
            Some((SpeechPriority::SAFETY, "flag_white", flags::WHITE))
        } else {
            None
        };

        if let Some((priority, clip, covers)) = alert {
            self.offered = covers;
            out.push(Candidate {
                priority,
                plan: wrap_with_radio(settings, SpeechPlan::clip(clip)),
                mark: Mark::Flags,
            });
        }
    }

    fn apply_mark(&mut self, ctx: &RaceContext<'_>, mark: &Mark) {
        if matches!(mark, Mark::Flags) {
            // Only what was said: another flag showing now is offered after the debounce.
            self.last_flags |= self.offered & ctx.snap.session_flags;
            self.last_flag_spoken = Some(Instant::now());
        }
    }

    fn on_session_reset(&mut self) {
        self.last_flags = 0;
        self.offered = 0;
        self.baseline_set = false;
        self.last_flag_spoken = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::context::{RaceContext, SessionMeta};
    use race_refinery_live::LiveSnapshot;

    fn ctx_with_flags(flags: u32) -> (LiveSnapshot, SessionMeta) {
        let snap = LiveSnapshot {
            track: "T".into(),
            session_type: "Race".into(),
            lap: 1,
            on_track: true,
            session_flags: flags,
            ..Default::default()
        };
        (snap, SessionMeta::default())
    }

    #[test]
    fn blue_flag_edge_triggers_after_baseline() {
        let settings = AppSettings {
            audio_flags_enabled: true,
            ..AppSettings::default()
        };
        let mut rule = FlagsRule::new();
        let fuel = Vec::<f32>::new();

        let (snap0, meta) = ctx_with_flags(0);
        let ctx0 = RaceContext::new(&snap0, &meta, &fuel);
        rule.before_tick(&ctx0, &settings);
        let mut out = Vec::new();
        rule.on_tick(&ctx0, &settings, &mut out);
        assert!(out.is_empty(), "baseline should not speak");

        let (snap1, meta1) = ctx_with_flags(flags::BLUE);
        let ctx1 = RaceContext::new(&snap1, &meta1, &fuel);
        rule.before_tick(&ctx1, &settings);
        out.clear();
        rule.on_tick(&ctx1, &settings, &mut out);
        assert_eq!(out.len(), 1);
        assert!(matches!(out[0].mark, Mark::Flags));
        assert_eq!(out[0].priority, SpeechPriority::SAFETY);
    }

    #[test]
    fn repeated_flag_is_new_after_it_clears() {
        let settings = AppSettings {
            audio_flags_enabled: true,
            ..AppSettings::default()
        };
        let mut rule = FlagsRule::new();
        let fuel = Vec::<f32>::new();
        let mut spoken = Vec::new();
        for flags in [0, flags::BLUE, flags::BLUE, 0, flags::BLUE] {
            let (snap, meta) = ctx_with_flags(flags);
            let ctx = RaceContext::new(&snap, &meta, &fuel);
            rule.before_tick(&ctx, &settings);
            let mut out = Vec::new();
            rule.on_tick(&ctx, &settings, &mut out);
            spoken.push(out.len());
            if let Some(c) = out.first() {
                rule.apply_mark(&ctx, &c.mark);
                rule.last_flag_spoken = None; // skip the debounce
            }
        }
        assert_eq!(spoken, [0, 1, 0, 0, 1]);
    }

    #[test]
    fn red_beats_yellow_on_same_tick() {
        let settings = AppSettings {
            audio_flags_enabled: true,
            ..AppSettings::default()
        };
        let mut rule = FlagsRule::new();
        let fuel = Vec::<f32>::new();
        let (snap0, meta) = ctx_with_flags(0);
        let ctx0 = RaceContext::new(&snap0, &meta, &fuel);
        rule.before_tick(&ctx0, &settings);
        rule.on_tick(&ctx0, &settings, &mut Vec::new());

        let (snap1, meta1) = ctx_with_flags(flags::RED | flags::YELLOW);
        let ctx1 = RaceContext::new(&snap1, &meta1, &fuel);
        let mut out = Vec::new();
        rule.on_tick(&ctx1, &settings, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].priority, SpeechPriority::CRITICAL);
    }

    fn clip_key(c: &Candidate) -> &str {
        match &c.plan {
            SpeechPlan::Clip(k) => k.as_str(),
            other => panic!("not a single clip: {}", other.display_text()),
        }
    }

    /// Feeds one tick per entry after a clear baseline, speaking whatever is offered and
    /// skipping the debounce. Returns what each tick said.
    fn spoken_per_tick(ticks: &[u32]) -> Vec<Option<(SpeechPriority, String)>> {
        let settings = AppSettings {
            audio_flags_enabled: true,
            ..AppSettings::default()
        };
        let mut rule = FlagsRule::new();
        let fuel = Vec::<f32>::new();
        let (snap0, meta) = ctx_with_flags(0);
        rule.before_tick(&RaceContext::new(&snap0, &meta, &fuel), &settings);
        ticks
            .iter()
            .map(|flags| {
                let (snap, meta) = ctx_with_flags(*flags);
                let ctx = RaceContext::new(&snap, &meta, &fuel);
                rule.before_tick(&ctx, &settings);
                let mut out = Vec::new();
                rule.on_tick(&ctx, &settings, &mut out);
                assert!(out.len() <= 1);
                let c = out.first()?;
                rule.apply_mark(&ctx, &c.mark);
                rule.last_flag_spoken = None; // skip the debounce
                Some((c.priority, clip_key(c).to_string()))
            })
            .collect()
    }

    fn clips(ticks: &[u32]) -> Vec<Option<String>> {
        spoken_per_tick(ticks)
            .into_iter()
            .map(|s| s.map(|(_, clip)| clip))
            .collect()
    }

    fn said(clip: &str) -> Option<String> {
        Some(clip.to_string())
    }

    #[test]
    fn each_flag_alone_gives_its_clip_and_priority() {
        // Raw SDK bits, so a wrong constant fails here.
        for (bit, priority, clip) in [
            (0x0000_0010, SpeechPriority::CRITICAL, "flag_red"),
            (0x0000_0001, SpeechPriority::CRITICAL, "flag_checkered"),
            (0x0002_0000, SpeechPriority::CRITICAL, "flag_disqualified"),
            (0x0001_0000, SpeechPriority::CRITICAL, "flag_black"),
            (0x0010_0000, SpeechPriority::CRITICAL, "flag_meatball"),
            (0x0000_0100, SpeechPriority::SAFETY, "flag_yellow_waving"),
            (0x0000_0008, SpeechPriority::SAFETY, "flag_yellow"),
            (0x0008_0000, SpeechPriority::SAFETY, "flag_black_warning"),
            (0x0000_0040, SpeechPriority::SAFETY, "flag_debris"),
            (0x0000_0020, SpeechPriority::SAFETY, "flag_blue"),
            (0x0000_0004, SpeechPriority::SAFETY, "flag_green"),
            (0x0000_0400, SpeechPriority::SAFETY, "flag_green"),
            (0x0000_0002, SpeechPriority::SAFETY, "flag_white"),
        ] {
            assert_eq!(
                spoken_per_tick(&[bit, bit]),
                [Some((priority, clip.to_string())), None],
                "{bit:#010x}"
            );
            assert!(crate::phrases::phrase(clip).is_some(), "no phrase: {clip}");
        }
    }

    #[test]
    fn higher_flag_wins_on_the_same_tick() {
        for (flags, clip) in [
            (flags::BLACK | flags::DEBRIS, "flag_black"),
            (flags::YELLOW | flags::DEBRIS, "flag_yellow"),
            (flags::DISQUALIFY | flags::BLACK, "flag_disqualified"),
        ] {
            assert_eq!(clips(&[flags]), [said(clip)]);
        }
    }

    #[test]
    fn two_flags_at_once_are_both_spoken() {
        let both = flags::BLACK | flags::REPAIR;
        assert_eq!(
            clips(&[both, both, both]),
            [said("flag_black"), said("flag_meatball"), None]
        );
    }

    #[test]
    fn covered_flags_are_not_repeated() {
        for (flags, clip) in [
            (YELLOWS, "flag_yellow_waving"),
            (
                flags::DISQUALIFY | flags::BLACK | flags::FURLED,
                "flag_disqualified",
            ),
            (flags::BLACK | flags::FURLED, "flag_black"),
            (GREENS, "flag_green"),
        ] {
            assert_eq!(clips(&[flags, flags]), [said(clip), None]);
        }
    }

    #[test]
    fn second_flag_waits_for_the_debounce_and_is_dropped_if_it_clears() {
        let settings = AppSettings {
            audio_flags_enabled: true,
            ..AppSettings::default()
        };
        let mut rule = FlagsRule::new();
        let fuel = Vec::<f32>::new();
        let both = flags::BLACK | flags::REPAIR;
        let mut spoken = Vec::new();
        for (flags, debounce_over) in [
            (0, false),
            (both, false),
            (both, false),         // held back by the debounce
            (flags::BLACK, false), // the meatball clears meanwhile
            (flags::BLACK, true),
        ] {
            if debounce_over {
                rule.last_flag_spoken = None;
            }
            let (snap, meta) = ctx_with_flags(flags);
            let ctx = RaceContext::new(&snap, &meta, &fuel);
            rule.before_tick(&ctx, &settings);
            let mut out = Vec::new();
            rule.on_tick(&ctx, &settings, &mut out);
            if let Some(c) = out.first() {
                rule.apply_mark(&ctx, &c.mark);
            }
            spoken.push(out.first().map(|c| clip_key(c).to_string()));
        }
        assert_eq!(spoken, [None, said("flag_black"), None, None, None]);
    }
}
