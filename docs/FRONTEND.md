# Frontend

## Entry

`index.html` → `src/main.tsx` → `shell/AppShell.tsx` (main app).

`monitor.html` → `src/monitor/main.tsx` → per-widget overlay host (window label `monitor-<kind>`).

## Layout

```
src/
  shell/           AppShell, FeatureNav (left rail), SessionPicker (Ctrl+K), icons
  features/
    registry.ts    Feature[] — Home, Analyze, Lap Library, Live, Overlays, Voice Studio, Settings
    home/          HomePage, ReadyPanel
    library/       LapLibraryPage (session table ~70% + focused lap list ~30%)
    analyze/       AnalyzePage, LapRail, LapSlots, LossStrip, TraceStack / TraceChart (SVG), CornerPanel, track map (Time/Lines/Pedals)…
    live/          LivePage, SessionLeaderboard
    overlays/      OverlaysPage, MonitorLayoutEditor, RecenterPanel
    voice-studio/  VoiceStudioPage, RecordTab, PreviewTab
    settings/      SettingsPage, VoicePackSection
  monitor/         Transparent overlay window entry
  shared/          api.ts, types.ts, format, toast, navigation, TierBadges
  widgets/         Coach, Standings, Relative, Radar, TrackMapWidget + widgets.css
  styles/          tokens.css, app.css, shell.css, home.css, analyze.css, overlays.css
```

Adding a surface: create `features/<id>/`, export a `Feature`, append to `registry.ts`. Each feature supplies a rail `Icon`; a page can render its own title and actions into the header with `HeaderSlot`. To jump to another surface from a page (for example Settings → Voice Studio), call `navigateToFeature(id)` from `shared/navigation.ts`.

## IPC

All `invoke` wrappers and shared DTOs live in **`src/shared/`** (not `src/lib/`). Typedoc entry points match that layout.

## Widgets

Widgets render coach / standings / relative / radar for the Live in-app preview, monitor overlay windows, and share shapes with VR SHM slots. Enable once in `overlayLayout`; place with `desktop*` (monitor) and `vr*` (headset).

## Styling

Global look: `src/styles/`. Inter, Barlow Semi Condensed and JetBrains Mono are bundled from `@fontsource` (no network). Widget-specific: `src/widgets/widgets.css`.
