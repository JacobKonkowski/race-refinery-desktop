# Race Refinery

[![CI](https://github.com/JacobKonkowski/race-refinery-desktop/actions/workflows/ci.yml/badge.svg)](https://github.com/JacobKonkowski/race-refinery-desktop/actions/workflows/ci.yml)

![RaceRefinery Logo](public/app-icon.png)

Race Refinery is a local iRacing telemetry tool for Windows: post-session IBT analysis, live shared-memory telemetry, a rule-based voice coach, and an in-headset HUD via Race Refinery’s OpenXR layer (plus a local web preview) (session analysis available on Mac as well).

## Quick start

```powershell
git clone https://github.com/JacobKonkowski/race-refinery-desktop.git
cd race-refinery-desktop
.\setup.ps1 -SkipBuild
npm run tauri dev
```

**Full setup + race-night checklist:** [docs/SETUP.md](docs/SETUP.md)  
**Contributor / architecture map:** [docs/FOUNDATION.md](docs/FOUNDATION.md) · [CODE_OF_CONDUCT.md](.github/CODE_OF_CONDUCT.md) · [SECURITY.md](.github/SECURITY.md) · [AI.md](.github/AI.md)

## Prerequisites

| Requirement | Notes |
|-------------|-------|
| [Rust](https://rustup.rs/) 1.89+ | Required by the `pitwall` crate |
| [Node.js](https://nodejs.org/) 20.19+ or 22.12+ | Frontend build and Tauri CLI |
| iRacing | Disk telemetry for IBT import; shared memory for live monitor |
| OpenXR VR runtime (optional) | In-headset HUD via Race Refinery’s OpenXR API layer |

### iRacing configuration

Add to `Documents\iRacing\app.ini`:

```ini
irsdkEnableMem=1    ; live telemetry (shared memory)
irsdkEnableDisk=1   ; IBT file recording
```

Record telemetry in-car with **Alt+L**. Files land in `Documents\iRacing\telemetry\*.ibt`.

## Features

The UI is a feature shell with **Home**, **Analyze**, **Lap Library**, **Live**, **Overlays**, **Voice Studio**, and **Settings** (`src/features/registry.ts`).

Full information on features in [docs/FEATURES.md](docs/FEATURES.md)

## Build & run

| Command | Purpose |
|---------|---------|
| `npm run tauri dev` | Dev mode |
| `npm run build` | Frontend only (`tsc` + Vite) |
| `npm run tauri build` | Release installer |
| `npm run docs:api` | rustdoc + TypeDoc from `src/shared` |
| `cargo test --manifest-path src-tauri/Cargo.toml --lib` | Backend unit tests |

## Data storage

- SQLite under `%LOCALAPPDATA%\race-refinery\` (schema **v2** — see [docs/DATA_MODEL.md](docs/DATA_MODEL.md))
- Settings JSON beside the DB (audio + VR + overlay layout for VR slots)
- Coach voice packs: built-in packs in `src-tauri/resources/audio/coach/default/` and `coach/puck/`, your packs under `%LOCALAPPDATA%\race-refinery\voice-packs\`

## Documentation

Start at [docs/FOUNDATION.md](docs/FOUNDATION.md) and [docs/README.md](docs/README.md).

## License

See repository license file.
