# Contributing

Thanks for helping improve Race Refinery.

---

## Prerequisites

Same as [SETUP.md](SETUP.md):

- Windows 10/11, Rust 1.89+, Node 20.19+ or 22.12+
- `npm install` then `npm run tauri dev`

---

## Commands

| Command | Purpose |
|---------|---------|
| `npm run tauri dev` | Dev app + hot reload |
| `npm run build` | Frontend production build |
| `npm run tauri build` | Release installer |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Rust unit tests |
| `npm run docs:api` | Generate rustdoc + TypeDoc (output in `docs/.api-out/`, gitignored) |

OpenXR layer build: [NATIVE_VR.md](NATIVE_VR.md) and [openxr-layer/README.md](../openxr-layer/README.md).

---

## Code layout

| Area | Path |
|------|------|
| IPC / state | `src-tauri/src/commands/mod.rs` |
| Live telemetry | `src-tauri/src/live/` |
| Audio coach + voice packs | `crates/race-refinery-audio/`, `src-tauri/src/commands/voice.rs` |
| Settings | `crates/race-refinery-settings/` |
| IBT analysis | `src-tauri/src/analysis/`, `ingest/`, `storage/` |
| VR | `src-tauri/src/vr/`, `openxr-layer/` |
| Frontend shell | `src/shell/`, `src/features/registry.ts` |
| Features | `src/features/analyze/`, `src/features/live/`, `src/features/voice-studio/`, `src/features/settings/` |
| Shared IPC | `src/shared/` |
| HUD widgets | `src/widgets/` |
| Monitor host | `src/monitor/`, `crates/race-refinery-monitor` |
| Docs hub | `docs/README.md` |

Start with [ARCHITECTURE.md](ARCHITECTURE.md) for the system map.

---

## Conventions

- Rust modules by domain; `#[tauri::command]` handlers in `src-tauri/src/commands/*.rs`
- IPC JSON uses **camelCase** (`serde(rename_all = "camelCase")`)
- TypeScript types in `src/shared/types.ts` mirror Rust structs
- Prefer `cargo test --manifest-path src-tauri/Cargo.toml --lib` for unit tests
- AI-assisted work follows the workflow in [CLAUDE.md](../CLAUDE.md); its plan files (`docs/plans/`) are local and not committed

---

## Coach voice clips

The coach plays only clips made ahead of time; nothing is synthesized at run time. Phrase keys and prompts live in `crates/race-refinery-audio/src/phrases.txt`. The two built-in packs (`src-tauri/resources/audio/coach/default/` and `coach/puck/`) are generated with the dev-time tool in [`tools/voicegen`](../tools/voicegen/README.md): `generate.py` makes the clips, `review.py` is where each clip and number chain is marked good or bad, and `export.py` copies a fully reviewed pack into the app. Never copy clips into those folders by hand. A new phrase key needs a clip in **each** built-in pack (the `every_built_in_pack_records_every_phrase` test enforces this). User packs are recorded in the app's Voice Studio. See [VOICE_PACKS.md](VOICE_PACKS.md) and [AUDIO_COACH.md](AUDIO_COACH.md).

---

## Dependencies

New dependencies must pass `deny.toml` (MIT-compatible licenses; nothing GPL). To check advisories locally before a push:

- `cargo deny check advisories` for Rust crates, including yanked releases.
- `npm audit` for the npm tree. Fix what sits inside the current version ranges with `npm audit fix`; never `--force`, which can downgrade a package. The remaining flagged packages are build, test or docs tooling, not shipped in the app.

Dependabot groups its weekly minor and patch updates into one pull request per ecosystem (npm and the Cargo workspace), and all GitHub Actions updates into one. Major updates still arrive one per pull request.

Keep the npm Tauri packages (`@tauri-apps/api`, `@tauri-apps/cli`, the plugins) on the same minor as their Rust crates, or `tauri build` stops; take a Dependabot update of one side only together with the other. See [RELEASING.md](RELEASING.md#tauri-versions).

---

## CI

[`.github/workflows/ci.yml`](../.github/workflows/ci.yml) on PRs to `main`:

- IPC drift check (`scripts/check-ipc-drift.ps1`)
- `npm test` → `npm run build`
- `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace --lib`
- `cargo deny check licenses bans sources`
- `cargo deny check advisories` runs as its own job, so a new advisory does not block unrelated merges
- `npm run docs:api` (smoke — rustdoc + TypeDoc)

---

## Documentation maintenance

| Code change | Update |
|-------------|--------|
| New Tauri command / event | `commands/mod.rs` `///`, `api.ts` TSDoc, **API.md** |
| New IPC type | `types.ts`, rustdoc, **DATA_MODEL.md** if stored |
| New settings field | **DATA_MODEL.md**, SETUP/LivePanel if user-facing |
| New audio message | **AUDIO_COACH.md**, `phrases.txt` (new keys show as missing in every pack) |
| Voice pack format / Voice Studio | **VOICE_PACKS.md** |
| Live field | **LIVE_TELEMETRY.md**, **COMPARISON.md** if SDK-related |
| Lap cleanup / pace rules | **ANALYSIS.md**, `analysis/cleanup.rs` |

Index: [docs/README.md](README.md). Prefer goal-oriented wording (what Race Refinery does); mention other apps only when needed for OpenXR load-order conflicts.

---

## Suggested reading order

1. `src-tauri/src/lib.rs`
2. `src-tauri/src/commands/mod.rs`
3. `src-tauri/src/live/mod.rs`
4. `crates/race-refinery-audio/src/lib.rs`
5. `src/shell/AppShell.tsx` + `src/shared/api.ts`
