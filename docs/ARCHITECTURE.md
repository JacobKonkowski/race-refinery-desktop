# Architecture

Race Refinery is a Tauri 2 + React desktop app with a **Cargo workspace** of domain crates
and a thin `src-tauri` composition root. See [FOUNDATION.md](FOUNDATION.md) for the
dependency table and contributor playbook.

```
┌─────────────────────────────────────────────────────────┐
│  React shell + features (Home | Analyze | Live | Overlays | …)            │
│  widgets catalog → monitor windows + VR HUD             │
└─────────────┬───────────────────────────┬───────────────┘
              │ invoke / events           │
┌─────────────▼───────────────────────────▼───────────────┐
│  race-refinery-desktop (commands / AppState)                  │
├──────────┬──────────┬──────────┬──────────┬─────────────┤
│ ingest   │ live     │ audio    │ monitor  │ vr          │
│ analysis │ storage  │ settings │ telemetry│             │
└──────────┴──────────┴──────────┴──────────┴─────────────┘
```

## Frontend

| Path | Role |
|------|------|
| `src/shell/` | AppShell, left rail, session picker (Ctrl+K) |
| `src/features/registry.ts` | Home, Analyze, Lap Library, Live, Overlays, Voice Studio, Settings |
| `src/features/analyze/` | Post-session UI |
| `src/features/live/` | Live / coach / monitor / VR controls |
| `src/features/voice-studio/` | Record and preview coach voice packs |
| `src/features/settings/` | MCP, appearance, audio coach and voice pack picker |
| `src/features/overlays/` | Monitor layout editor, VR placement, OpenXR layer, recenter bindings |
| `src/features/home/` | Last-session debrief, personal bests, ready-to-drive checks |
| `src/shared/` | api, types, format, toast, i18n, navigation (`navigateToFeature`) |
| `src/widgets/` | Shared presentational widgets |
| `src/monitor/` | Monitor window entry (when present) |

## Live data paths

1. **UI** — ~10 Hz snapshot  
2. **Monitor** — always-on-top Tauri windows per enabled widget  
3. **Native VR** — ~30 Hz SHM for OpenXR layer  
4. **Web HUD** — `:17342`  
5. **Audio** — 250 ms rule engine poll; callouts play from the active voice pack ([AUDIO_COACH.md](AUDIO_COACH.md), [VOICE_PACKS.md](VOICE_PACKS.md))  

## Related

- [FOUNDATION.md](FOUNDATION.md) — crates and rules  
- [NATIVE_VR.md](NATIVE_VR.md) — OpenXR details  
- [PLUGINS.md](PLUGINS.md) — extension seams  
