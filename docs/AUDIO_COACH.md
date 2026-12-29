# Audio coach

The live audio coach speaks race-engineer callouts while you drive. **Runtime policy:** every word is a clip from the active **voice pack**, made ahead of time (recorded, or generated for the built-in packs). Nothing is synthesized at run time: fixed lines (flags, traffic, fuel calls) are one clip each, and numbers (lap and sector times, gaps, deltas, positions, fuel, incident counts) are composed from number and glue clips. A callout whose clips the pack lacks is skipped, never synthesized.

The app ships two built-in packs, Heart (`default`) and Puck (`puck`). Your own packs are recorded in the app's **Voice Studio** and shared as a zip or a folder. See [VOICE_PACKS.md](VOICE_PACKS.md) for the pack format, recording workflow, and sharing.

---

## Pipeline

```mermaid
flowchart LR
  Snap[LiveSnapshot] --> Engine[CoachEngine::poll]
  Engine --> Plan[SpeechPlan]
  Plan --> Queue[SpeechQueue]
  Queue --> Player[AudioPlayer rodio]
  Pack[Active VoicePack] --> Player
  Player --> Speakers[Speakers]
```

| Module (`crates/race-refinery-audio/src/`) | Role |
|--------|------|
| `engine/` + `rules/*` | Priority logic, edge detection, session modes (`coach.rs` re-exports `RaceEngine`) |
| `speech.rs` | `SpeechPlan` / `SpeechUnit` (clip, pause, sequence); `display_text` for the UI |
| `phrasing.rs` | Composes numbers, times, fuel, and incident counts from clips |
| `phrases.rs` + `phrases.txt` | Phrase registry: every clip key, its prompt, tier (Spotter / Engineer), and category |
| `pack.rs` | `VoicePack` (load, status, save), `PackStore` (bundled + user + folder packs, resolve, create, delete) |
| `pack_io.rs` | Clone, zip export / import, import a folder of WAVs |
| `player.rs` | Renders a plan from pack clips (30 ms crossfades), limits the phrase for playback, built-in radio beep, missing-clip reporting |
| `record.rs` | Mic capture (cpal), take saving with one-level undo |
| `dsp.rs` | Take clean-up: resample, high-pass, trim, noise gate, normalize, fades. Playback limiting is separate from the saved take |
| `preview.rs` | Voice Studio preview: preset callouts, composer, Spotter playlist |
| `queue.rs` | Serializes playback; one line at a time |
| `session_mode.rs` | Practice / qual / race behavior |
| `lib.rs` | `AudioCoachService` — 250 ms poll loop, status, test callout |

### Which pack plays

`audioCoachPackId` selects the pack: `default` or `puck` (the built-in packs), a user pack id (a folder under `%LOCALAPPDATA%\race-refinery\voice-packs\`), or an absolute path to a linked folder pack. An unknown or unreadable reference falls back to `default` with a warning in the log. The coach re-resolves the pack and volume before every callout, so switching packs in Settings or recording new clips takes effect on the next line without restarting the coach.

Playback raises each rendered phrase so its voiced frames sit near −12 dBFS, and a lookahead limiter holds peaks at about −1 dBFS. Recording-time normalize still stores takes near −18 dBFS; the limiter does not rewrite them. The volume slider scales that playback level from silence to full. Voice Studio preview uses the same render path, so a test line matches the coach.

The built-in packs ship in `src-tauri/resources/audio/coach/default/` and `coach/puck/` (bundled via `bundle.resources` in `tauri.conf.json`; the list is `BUILT_IN_PACKS` in `pack.rs`). At startup the host passes the resolved `default` folder (Tauri resource dir in a packaged build, the `src-tauri` tree under `tauri dev`) to `AudioCoachService::set_clips_dir`; `puck` is found beside it. Both are read-only in the app, generated ahead of time with Kokoro-82M via `tools/voicegen`, and hold a clip for every registry phrase.

### Playback

A plan's clips are rendered into runs: consecutive clips and pauses are stitched into one buffer with a 30 ms linear crossfade between clips, so a composed number plays as one phrase instead of separate words. `audioCoachVolume` is applied on the sink. Coach playback and Voice Studio previews share one speak lock, so they never talk over each other.

**Missing clips:** the player skips any clip the pack lacks and logs a warning once per key. If nothing spoken is left (only the beep or pauses), the whole callout is dropped. `test_audio_coach` returns the missing keys so the UI can say what to record.

**Radio beep:** `audioRadioEffectsEnabled` plays a short two-tone chirp before each call. It is synthesized in code (a tone, not speech) unless the pack provides `radio_beep.wav`.

---

## Speech plans

- **Clip** — flags, traffic, race clock, stock fuel calls (`flag_yellow`, `pack_car_left`, `fuel_low`, …)
- **Sequence** — clips and pauses in order (typical lap: `lap` `n12` pause `n1` `minute` `n20` `n9` `point` `n5`)

`phrasing.rs` builds every number from clips:

| Value | Clips |
|-------|-------|
| 0–20, round tens | One clip (`n7`, `n15`, `n20`, `n70`) |
| 21–99 | Tens + ones (`29` → `n20` `n9`, `75` → `n70` `n5`) |
| 100+ | Digit by digit (`105` → `n1` `n0` `n5`) |
| Lap / sector time | Tenths in radio cadence: `1:29.452` → "one minute twenty-nine point five"; seconds under ten use `oh` (`1:05.3` → "one oh five point three"); under a minute there is no minute word |
| Delta | The number (tenths under a second, `1 tenth`, never `0 tenths`; else seconds to a tenth), then one clip naming what it is against. `faster` / `slower` is left out when that clip already says it: "3 tenths off best pace" (`pace_off_pb_intro`), "2 tenths off best sector" (`off_best_sector`), "1 tenth slower versus previous lap" (`versus_previous_lap`). Laps and sectors share one window of 50 ms, the smallest difference the coach can say: faster than the best by any amount is "New personal best" / "New best sector", up to (not including) 50 ms slower is "Matching your best", 50 ms or more slower is the number + the off-best clip |
| Gap | Seconds to a tenth, no trailing `.0` (`3 seconds`, `2 point 4 seconds`) |
| Position | `position` + number ("position twenty-four", shown as `P24`); after `position_up` / `position_down` just the number |
| Fuel | At lap end: `fuel` + liters, then `about` N `laps` when the range is known ("fuel twelve liters, about six laps"), or `fuel_pit_this_lap` at 1.5 laps or less. The low-fuel call keeps `of_fuel` ("fuel low. twelve liters, about six laps of fuel") |
| Fuel short | `about` N `laps` `short` |
| Incidents | `incident_intro` + count, plus `limit` + limit once within two of it |

A 180 ms pause separates a lap or sector number from its time, so "lap 20, 1 minute" is not heard as "lap twenty-one minute". `SpeechPlan::display_text` reads number clips back as digits for the UI (`[lap] 12, 1 minute 29.5, 3 tenths off best pace.`).

---

## Priority and suppression

At most **one alert per poll** (250 ms). Highest eligible priority wins; lower priorities wait for the next tick (not dropped).

| Priority | Category | Examples |
|----------|----------|----------|
| 1 | Critical | Red, checkered, disqualified, black, meatball |
| 2 | Safety | Yellow (incl. waving), black flag warning, debris, blue, green, white, incidents |
| 3 | Pack | Car left/right, three-wide, two-wide (4 s cooldown) |
| 4 | Race | Fuel-to-finish, low fuel, pit-this-lap |
| 5 | Pace | Sector/lap summaries, gap summaries |
| 6 | Strategy | Race clock, pits open, position changes |

**Pit / off-track suppression:** Pack, race, pace, gap, and strategy alerts are muted on pit road or off track. Flags and incidents still announce.

**Chatter level** (`audioCoachChatterLevel`): `minimal` trims pace/strategy; `verbose` allows more gap and pack-clear callouts.

Per-category toggles in settings: pack, flags, incidents, fuel/race, gaps, pace, strategy, race clock, pits open, pack clear.

---

## Message catalog (summary)

| Area | Triggers | Clips |
|------|----------|-------|
| Session intro | Telemetry connect | `intro_online` `intro_good_luck` |
| Flags | `SessionFlags` edges | `flag_*`, one per flag; see [Flags](#flags) |
| Incidents | `PlayerCarMyIncidentCount` increase | `incident_intro` + count (+ `limit` + limit) |
| Pack | `CarLeftRight` / `pack_state` | `pack_*` |
| Sector complete | Sector boundary cross | `sector` + number + time, then one comparison with that sector's best (`pb_sector`, `pace_matching_best`, or delta + `off_best_sector`; nothing the first time through), then `pace_on_pb` only after `pb_sector` or a first pass, when the running lap is 50 ms or more up. The comparison is made, and the best moved, when the sector is driven, whether or not its callout is spoken: once per sector per lap, from the live list or, for any sector of the lap just ended not yet compared, from the snapshot's `finishedLap`. Of those found in `finishedLap` only the last sector is spoken, and only until that lap's lap callout is prepared or the next lap's first sector is done |
| Lap complete | Lap increment | `lap` + number + time, then `pb_new` or delta + `pace_off_pb_intro` (nothing on the first timed lap); then, when the lap before was valid, 50 ms or more off the best, and the two laps differ by 50 ms or more, delta + `versus_previous_lap` from the two lap times; then position, gaps, fuel |
| Gaps | Lap end or threshold cross | `gap_ahead` / `gap_behind` + seconds, or `gaining_*` / `losing_*` |
| Race fuel | `SessionLapsRemain` vs fuel estimate | `fuel_*` + liters / laps |
| Race clock | Time/lap milestones | `race_*` |
| Pits open | `PitsOpen` edge | `pits_open` |
| Position | Class position change at lap end | `position_up` / `position_down` + number |

### Flags

When several flags appear together, the one highest in this table is called first.

| Flag | Line | Priority | Clip | Also covers |
|------|------|----------|------|-------------|
| Red | "Red flag." | Critical | `flag_red` | |
| Checkered | "Checkered flag." | Critical | `flag_checkered` | |
| Disqualified | "Disqualified." | Critical | `flag_disqualified` | Black, furled black |
| Black | "Black flag." | Critical | `flag_black` | Furled black |
| Meatball (repair) | "Meatball flag. Pit for repairs." | Critical | `flag_meatball` | |
| Waving yellow | "Waving yellow." | Safety | `flag_yellow_waving` | Yellow |
| Yellow | "Yellow. Caution." | Safety | `flag_yellow` | Waving yellow |
| Furled black | "Black flag warning." | Safety | `flag_black_warning` | |
| Debris | "Debris on track." | Safety | `flag_debris` | |
| Blue | "Blue. Faster car." | Safety | `flag_blue` | |
| Green, or green held | "Green flag. Go." | Safety | `flag_green` | The other green |
| White | "White flag. Last lap." | Safety | `flag_white` | |

Two flags showing together are both called: the second follows once 800 ms have passed since
the first was called, if it is still showing. A flag the spoken line already covers (last
column) is not called again. Each flag is called once until it clears. Flags already showing
when the coach first sees a session are not called.

Full phrase list with prompts: [`crates/race-refinery-audio/src/phrases.txt`](../crates/race-refinery-audio/src/phrases.txt).

---

## Session modes

`session_mode.rs` adjusts copy and which alerts fire:

- **Practice** — pace vs personal best emphasized
- **Qualifying** — position and gaps after every lap
- **Race** — fuel strategy, race clock, pits open, position callouts

Session reset clears coach state when track or session type changes.

---

## How to add a new callout

1. Add the key and its spoken prompt to `phrases.txt` under the right tier and category. Spotter lines stand alone; Engineer clips are chained (numbers, glue words). Keys are part of the pack format: renaming one orphans that clip in every existing pack.
2. Implement detection in `engine/rules/<topic>.rs` and register it in the rule set.
3. Return `(SpeechPriority, SpeechPlan)`; use `SpeechPlan::sequence` for clip + numbers, building numbers with the `phrasing.rs` helpers (`push_uint`, `push_lap_time`, `push_delta`, `push_liters`, …). The `every_emitted_clip_has_a_phrase` test fails if a rule emits a key the registry lacks.
4. Wire a settings toggle in `AppSettings` + `features/live/LivePage.tsx` if needed.
5. Add a clip for the new key to **each** built-in pack (generated with `tools/voicegen`, reviewed, then copied with `export.py`); `every_built_in_pack_records_every_phrase` requires them to be complete. User packs show the key as missing in Voice Studio until it is recorded. Document the callout here and in [COMPARISON.md](COMPARISON.md) if SDK-driven.

---

## IPC

| Command | Purpose |
|---------|---------|
| `start_audio_coach` | Start poll loop (requires live monitor) |
| `stop_audio_coach` | Stop queue and player |
| `get_audio_coach_status` | Active flag, last message, active pack id / name, Spotter and Engineer completeness |
| `get_audio_coach_message` | Last spoken line |
| `test_audio_coach` | One-shot lap callout, the same line as the Voice Studio "Lap time + delta" preset ("Lap 12, 1 minute 29.5, 3 tenths off best pace", after the radio beep when it is on), with the active pack and volume; returns the text and any missing clip keys |

Voice pack, recording, and preview commands are listed in [VOICE_PACKS.md](VOICE_PACKS.md) and [API.md](API.md).

Auto-starts when `audioCoachEnabled` is true and live monitor starts.
