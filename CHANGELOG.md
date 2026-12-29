# Changelog

All notable changes to Race Refinery are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Modular foundation work in progress (workspace crates, dual-surface widgets, OSS hygiene).
- **Voice Studio** and shareable **voice packs**: record the coach in-app (hold Space, take clean-up, undo), preview composed callouts, and import / export zips or linked folders. See [docs/VOICE_PACKS.md](docs/VOICE_PACKS.md).
- **Home page** with a debrief of the last session (where the time went and why), personal bests with trends, and a ready-to-drive checklist.
- **Session picker** (Ctrl+K) on every page, and comparison against your all-time best from another session.
- **Overlays page** with a drag-to-place monitor layout editor.
- **Puck**, a second built-in coach voice, read-only and selectable in Settings → Audio coach like any other pack.
- **Penalty flag callouts**: the coach now calls the meatball ("Meatball flag. Pit for repairs."), a disqualification ("Disqualified.") and the furled black flag ("Black flag warning."). With the debris line below that makes four new clips, `flag_debris`, `flag_meatball`, `flag_disqualified` and `flag_black_warning`, in both built-in voices; a pack you recorded shows them as missing in Voice Studio and stays silent for those flags until you record them.

### Changed

- **Release pipeline fixed.** Tag builds now bundle the OpenXR layer, attach both installers to a draft pre-release, and can be run by hand; the npm Tauri packages are aligned with the Rust crate (2.12). No change to the app.
- **Dependencies updated** to clear security advisories and yanked releases (`serde_json`, `serde`, `pin-project-lite`; the npm test and build tooling, including `vitest` 5). Dependabot now groups minor and patch updates into one pull request per ecosystem. No change to the app.
- **`sha2` updated to 0.11.** The hash that recognizes an already imported IBT is unchanged. No change to the app.
- **`windows` updated to 0.62**, used for wheel buttons and the VR layer. The Windows calls are the same. No change to the app.
- **Frontend build tools updated** to `vite` 8 and `@vitejs/plugin-react` 6. Building from source needs Node 20.19+ or 22.12+.
- **Chart library updated** to `recharts` 3. The charts keep their tire order and mouse behavior.
- **Renamed from PitWall to Race Refinery.** Bundle ID is now `com.racerefinery.desktop`, crates are `race-refinery-*`, the OpenXR layer is `XR_APILAYER_RACE_REFINERY_overlay` (`race-refinery-openxr-layer.dll`), and the VR shared memory is `Local\RaceRefineryVR`.
- **Clean break, no migration.** Settings, the session database, and the track map cache now live in `%LOCALAPPDATA%\race-refinery\` and start fresh; the old `%LOCALAPPDATA%\pitwall-desktop\` folder is not read. Reinstall the VR layer from Live → Install VR layer; installing removes any old PitWall layer registration.
- **Audio coach is clips-only.** Piper and Windows speech are gone. Every word is a clip from the active voice pack, made ahead of time; nothing is synthesized at run time. Retired settings `audioCoachVoice` / `audioCoachRate` are ignored on load.
- **New default coach voice, Heart**, generated ahead of time with Kokoro-82M and reviewed clip by clip. The pack id stays `default`, so no setting changes; the recorded default voice is removed.
- **Clearer lap, sector and fuel callouts.** Every delta now says what it is against, once: "Lap 12, 1 minute 29.5, 3 tenths off best pace", "1 tenth slower versus previous lap", "Sector 2, 31.4, 2 tenths off best sector". A sector makes one comparison with its best, plus "On personal best pace" when the lap is up; the session-best delta is gone from lap and sector callouts. The previous-lap figure is now worked out from the two lap times instead of iRacing's running delta, which already belonged to the new lap. Lap-end fuel says "Fuel 12 liters, about 6 laps". The Voice Studio presets and the Settings test callout say the same lines. One new clip, `off_best_sector`, is in both built-in voices; a pack you recorded shows it as missing in Voice Studio and says "Sector 2, 31.4, 2 tenths" until you record it.
- **One window for lap and sector comparisons.** Laps and sectors now use the same edges, at 50 ms: any faster time is a new best, up to 50 ms slower is "Matching your best", and 50 ms or more says the difference. The previous-lap line needs 50 ms between the laps (was 80), and "On personal best pace" follows only a new best sector or a first pass, with the lap 50 ms or more up.
- **Track names include the layout** (e.g. `Daytona International Speedway - Oval`), so layouts no longer share a map or compare with each other. Existing sessions are renamed from their IBT on launch when the file is still there.

- **Redesigned interface**: left navigation rail, new default palette with timing-screen purple and green, and bundled fonts.
- **Analyze rebuilt** around A / B lap slots, a per-corner time strip, zoomable traces, and a corner panel. It opens the newest session instead of an empty page.
- VR and monitor overlay controls moved from Live and Settings to Overlays.

### Fixed

- Theoretical best ignores laps with missing sectors, and consistency is measured within one sub-session.
- Auto-import waits until iRacing finishes recording, and a folder scan continues past a file it cannot read.
- Re-import is all-or-nothing and keeps the session's laps in saved sets.
- Files picked in the import dialog can be outside the telemetry folder.
- Coach: fuel use per lap is measured at the line, and a flag is announced again after it clears.
- Coach: the debris flag was called as "Black flag" and a real black flag was not called at all. Debris now says "Debris on track." and the black flag says "Black flag."
- Coach: when two flags showed at the same time, only one was called. Both are now called, one after the other, if the second is still showing.
- Voice pack manifests cannot point outside the pack folder.
- Live: sectors are only timed when their start was seen, speed is in km/h, and stopping clears the page.
- Live: the first and last sector of a lap are timed from where the car crosses the line, not the next 10 Hz frame, so they are right to a few milliseconds and the sectors add up to the lap time.
- Coach: a sector's best is kept when the sector is driven, so a callout held back by another no longer gives a false "New best sector" later. This includes the last sector, which the coach used to miss on most laps: it is now read from the finished lap kept on the live snapshot (`finishedLap`), and called on most laps.
- Settings are saved atomically; a damaged file no longer resets every setting.
- MCP `corner_consistency` ignores repeated laps and accepts at most 100.
- VR: OpenXR layer state is per instance, widget opacity works, and the HUD server no longer allows other web pages to read telemetry.
- VR: the coach panel no longer shows "CLEAR", and traffic labels (car left / right, three wide) take the place of fuel and speed at the bottom instead of being drawn over them.
- Voice Studio cancels a held recording when the window loses focus.

## [0.1.0] - 2026-09-09

### Added

- Analyze (IBT import) and Live (telemetry, Path B audio coach, native OpenXR HUD)
- Lap cleanup (phantom / sticky times / coverage-based pace eligibility)
