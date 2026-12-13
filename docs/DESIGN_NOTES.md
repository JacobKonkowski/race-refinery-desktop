# Design notes

Short rationale for non-obvious decisions (ADR-lite). Each entry: context → decision → consequences.

---

## Sector 0 at 0% is ignored

**Context:** iRacing exposes a sector marker at the start/finish line that does not represent a timed sector.

**Decision:** Both live (`tracker.rs`) and post-session (`analysis/sectors.rs`) skip sector 0 crossings at 0% lap distance.

**Consequences:** S1/S2/S3 align with in-sim sector times; no spurious sub-second "sector" at lap start.

---

## Gaps use `CarIdxF2Time`, not physical distance

**Context:** SDK exposes time-behind-leader per car, not reliable on-track distance to neighbors.

**Decision:** Gap ahead/behind = difference in `CarIdxF2Time` between adjacent positions.

**Consequences:** Gaps match iRacing timing screens; not useful for spatial "meters to car ahead" in traffic.

---

## `CarLeftRight` is Int32 enum, not a bitfield

**Context:** Early code treated pack state as flags; iRacing sends discrete enum values.

**Decision:** `car_idx_frame.rs` reads Int32; `pack.rs` maps explicit variants (clear, left, right, three-wide, two-wide).

**Consequences:** Correct three-wide and two-wide callouts; no false combos from bitwise OR.

---

## One alert per poll + speech queue

**Context:** Unbounded speech would stack unintelligibly under yellow + pack + lap complete.

**Decision:** Coach picks highest priority per 250 ms tick; `SpeechQueue` plays one plan at a time.

**Consequences:** Lower priority waits; nothing is silently dropped except by chatter-level filtering.

---

## Voice packs made ahead of time, no speech synthesis at run time

**Context:** Earlier builds baked clips with a neural TTS voice (Piper) and synthesized free-form lines live, with Windows speech as a fallback. Short synthesized words, numbers especially, came out slurred or with a trailing mumble, and drivers described the result as robotic or drunk. Cloud voices were ruled out: the app is local-only and free to run.

**Decision:** Every word the coach says is a clip in a **voice pack**, made ahead of time, recorded or generated. Nothing is synthesized while you drive. The app ships a Voice Studio that records, cleans, and previews packs, and packs are shared as zips or folders. Free-form lines (track name, session type, tyre compound) were dropped or rewritten as fixed phrases, and numbers are composed from a small set of clips: 0–20 and the round tens, with 21–99 as tens + ones and 100+ digit by digit. The phrase registry is split into a **Spotter** tier (stand-alone safety and traffic lines) and an **Engineer** tier (numbers and glue words), so a partly recorded pack still covers the calls that matter most. A callout with a missing clip is skipped rather than filled in by a robot voice.

**Consequences:** No synthesis at run time and no model download (the old 78 MB voice is gone). Any voice beyond the built-in ones has to be recorded or imported. Prosody across chained number clips is flatter than a spoken sentence, which flat number clips mitigate. Speed is whatever the clip holds (the old `audioCoachRate` setting is retired). Adding a callout means adding a registry key that every pack must then cover, the built-in ones included.

**Built-in voices are generated ahead of time.** The first built-in pack was a set of human recordings. It was replaced by two voices (Heart, the default, and Puck) generated with Kokoro-82M by the dev-time tool in `tools/voicegen`, because the generated voices sounded better by ear: on a local review page every clip and every chained number sequence was compared with the recordings and marked good or bad, and the recordings lost throughout. What keeps this honest: each clip is reviewed by a person before it ships, and `export.py` refuses a pack with any clip or chain not marked good; the model's licence (Apache-2.0) is credited in `NOTICE`; and the coach still only plays fixed files, so nothing slurs or changes between sessions. User packs are still recorded in Voice Studio.

---

## Native OpenXR layer vs pre-rendered SHM pixels

**Context:** Compositing pre-rendered browser bitmaps in SHM was explored; text clarity and widget layout suffered.

**Decision:** C++ implicit API layer hooks `xrEndFrame`, draws with Direct2D per widget slot, reads structured SHM.

**Consequences:** Crisp text in VR; requires layer install and OpenXR mode; see [NATIVE_VR.md](NATIVE_VR.md).

---

## Seqlock on `Local\RaceRefineryVR`

**Context:** Rust writer (~30 Hz) and C++ reader (per frame) share one memory block.

**Decision:** Seqlock protocol in `shm.rs` / `race_refinery_vr_shm.h` — reader retries on torn reads.

**Consequences:** No mutex in the compositor hot path; occasional retry on conflict.

---

## Pit / off-track suppression

**Context:** Pace and pack callouts in the pits are noise.

**Decision:** Mute pack, race, pace, gap, and strategy on pit road or off track; keep flags and incidents.

**Consequences:** Cleaner radio; player still hears safety-critical calls in the paddock.

---

## The line is interpolated; laps and sectors share one 50 ms window

**Context:** Frames come at 10 Hz. Sector boundaries were interpolated between frames, but a lap ended on the frame where `Lap` changed, so the first sector read short and the last long by up to 100 ms, differently each lap. Laps and sectors were also compared with different, overlapping edges (20, 50 and 80 ms), and a sector's best moved only when its callout was spoken.

**Decision:** Time the start/finish line from the frames either side of the `LapDistPct` wrap, as for a boundary, and use that one time for both the lap that ends and the one that begins. Compare laps and sectors with one window of 50 ms, the smallest difference the coach can say (`1 tenth`): faster is a new best, under 50 ms slower is matching, 50 ms or more is the difference. Move a sector's best when it is driven.

**Consequences:** Sectors are good to a few milliseconds and add up to the lap time (the live loop logs the check). A new best by 1 ms is called a new best. A sector held back by a higher-priority callout no longer leaves a stale best behind.

---

## Related docs

- [AUDIO_COACH.md](AUDIO_COACH.md) — priority details
- [LIVE_TELEMETRY.md](LIVE_TELEMETRY.md) — sector and merge logic
- [VR_NATIVE_SPIKE.md](VR_NATIVE_SPIKE.md) — original layer research
