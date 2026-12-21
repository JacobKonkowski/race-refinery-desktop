use race_refinery_live::PackState;
use race_refinery_settings::{AppSettings, ChatterLevel};

use super::super::phrasing::{push_delta, push_delta_amount};
use super::super::speech::{SpeechPlan, SpeechUnit};

pub fn pack_clear_clip(prev_pack: PackState) -> &'static str {
    match prev_pack {
        PackState::CarLeft | PackState::TwoCarsLeft => "pack_clear_left",
        PackState::CarRight | PackState::TwoCarsRight => "pack_clear_right",
        _ => "pack_clear",
    }
}

/// The smallest difference the coach can say ("1 tenth"), and the one window
/// for every lap and sector comparison: a time below its best is a new best,
/// up to this much slower is "Matching your best", and from here on the
/// difference is spoken. Also the least the running lap must be up for
/// "On personal best pace", and laps must differ by for the previous-lap line.
pub const PACE_WINDOW_MS: f64 = 50.0;

/// How far off a best: "3 tenths" + `suffix_clip` ("off best pace", "off best
/// sector"), which already says the direction. Under [`PACE_WINDOW_MS`] slower
/// is "Matching your best". Callers pass only a delta of zero or more; a faster
/// time is a new best and has its own clip.
pub fn push_off_best(units: &mut Vec<SpeechUnit>, delta_ms: f64, suffix_clip: &str) {
    if delta_ms < PACE_WINDOW_MS {
        units.push(SpeechUnit::Clip("pace_matching_best".into()));
        return;
    }
    push_delta_amount(units, delta_ms);
    units.push(SpeechUnit::Clip(suffix_clip.into()));
}

/// "1 tenth slower versus previous lap" (or faster).
pub fn push_versus_previous_lap(units: &mut Vec<SpeechUnit>, delta_ms: f64) {
    push_delta(units, delta_ms);
    units.push(SpeechUnit::Clip("versus_previous_lap".into()));
}

pub fn estimate_laps_remaining(fuel_level: f32, fuel_per_lap: &[f32]) -> Option<f32> {
    if fuel_per_lap.is_empty() || fuel_level <= 0.0 {
        return None;
    }
    let avg: f32 = fuel_per_lap.iter().sum::<f32>() / fuel_per_lap.len() as f32;
    if avg < 0.05 {
        return None;
    }
    Some(fuel_level / avg)
}

pub fn chatter_allows_normal(settings: &AppSettings) -> bool {
    settings.audio_coach_chatter_level != ChatterLevel::Minimal
}

pub fn chatter_is_verbose(settings: &AppSettings) -> bool {
    settings.audio_coach_chatter_level == ChatterLevel::Verbose
}

pub fn chatter_allows_verbose(settings: &AppSettings) -> bool {
    chatter_allows_normal(settings)
}

/// Scale cooldown durations by chatter level.
pub fn chatter_cooldown_multiplier(settings: &AppSettings) -> f64 {
    match settings.audio_coach_chatter_level {
        ChatterLevel::Minimal => 1.5,
        ChatterLevel::Normal => 1.0,
        ChatterLevel::Verbose => 0.75,
    }
}

pub fn maybe_radio_prefix(settings: &AppSettings, units: &mut Vec<SpeechUnit>) {
    if settings.audio_radio_effects_enabled {
        units.insert(0, SpeechUnit::Clip("radio_beep".into()));
    }
}

pub fn wrap_with_radio(settings: &AppSettings, plan: SpeechPlan) -> SpeechPlan {
    if !settings.audio_radio_effects_enabled {
        return plan;
    }
    match plan {
        SpeechPlan::Clip(key) => SpeechPlan::sequence(vec![
            SpeechUnit::Clip("radio_beep".into()),
            SpeechUnit::Clip(key),
        ]),
        SpeechPlan::Sequence(mut units) => {
            maybe_radio_prefix(settings, &mut units);
            SpeechPlan::Sequence(units)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_clear_clip_matches_prior_side() {
        assert_eq!(pack_clear_clip(PackState::CarLeft), "pack_clear_left");
        assert_eq!(pack_clear_clip(PackState::TwoCarsRight), "pack_clear_right");
        assert_eq!(pack_clear_clip(PackState::ThreeWide), "pack_clear");
        assert_eq!(pack_clear_clip(PackState::Clear), "pack_clear");
    }
}
