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

### Changed

- **Renamed from PitWall to Race Refinery.** Bundle ID is now `com.racerefinery.desktop`, crates are `race-refinery-*`, the OpenXR layer is `XR_APILAYER_RACE_REFINERY_overlay` (`race-refinery-openxr-layer.dll`), and the VR shared memory is `Local\RaceRefineryVR`.
- **Clean break, no migration.** Settings, the session database, and the track map cache now live in `%LOCALAPPDATA%\race-refinery\` and start fresh; the old `%LOCALAPPDATA%\pitwall-desktop\` folder is not read. Reinstall the VR layer from Live → Install VR layer; installing removes any old PitWall layer registration.
- **Audio coach is clips-only.** Piper and Windows speech are gone. Every word is a clip from the active voice pack, made ahead of time; nothing is synthesized at run time. Retired settings `audioCoachVoice` / `audioCoachRate` are ignored on load.
- **New default coach voice, Heart**, generated ahead of time with Kokoro-82M and reviewed clip by clip. The pack id stays `default`, so no setting changes; the recorded default voice is removed.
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
- Voice pack manifests cannot point outside the pack folder.
- Live: sectors are only timed when their start was seen, speed is in km/h, and stopping clears the page.
- Settings are saved atomically; a damaged file no longer resets every setting.
- MCP `corner_consistency` ignores repeated laps and accepts at most 100.
- VR: OpenXR layer state is per instance, widget opacity works, and the HUD server no longer allows other web pages to read telemetry.
- Voice Studio cancels a held recording when the window loses focus.

## [0.1.0] - 2026-09-09

### Added

- Analyze (IBT import) and Live (telemetry, Path B audio coach, native OpenXR HUD)
- Lap cleanup (phantom / sticky times / coverage-based pace eligibility)
