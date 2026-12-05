# Features

Race Refinery exposes features via `src/features/registry.ts`: **Home**, **Analyze**, **Lap Library**, **Live**, **Overlays**, **Voice Studio**, and **Settings**.

## Home

| Capability | Notes |
|------------|-------|
| Last session | Newest session by date: best lap (against other sessions on that track and car), theoretical best, consistency, median fuel |
| Where the time went | `session_debrief`: the three corners where a typical clean lap loses most to the best lap, with a likely cause. A row opens Analyze on that corner |
| Personal bests | `list_personal_bests`: best and theoretical lap per track and car, with a best-per-session trend |
| Ready to drive | Live monitor, telemetry recording, auto-import, VR layer, voice pack |

**Ctrl+K** opens the session picker on every page.

## Lap Library

| Capability | Notes |
|------------|--------|
| Session table | ~70% sortable/filterable session table (date, track, car, type, lap count, best pace) + ~30% focused lap list. Search, column filters, hide-no-pace-eligible. No Sets chrome, draft bag, or membership checkboxes on this tab |
| Open flow B | Session **Open in Analyze** or lap row click opens that outing in Analyze |
| Sets | Deferred to a separate tab later (tables/API remain) |
| Import | File / folder pickers; folder watcher auto-import |

## Analyze

| Capability | Notes |
|------------|--------|
| Session | Opens the newest session by default. The header names it and opens the session picker |
| Lap slots | **A** is compared against **B**. Select a slot, then click a lap; right-click or Shift-click sets B. B starts as the session best and can be the all-time best from another session. Purple = session best, green = all-time best |
| Time strip | Every corner tinted by time lost or gained. Clicking one zooms the traces and map and shows its detail |
| Lap table | Shows all loaded laps by default; session type grouping; sectors; `paceEligible`; optional tire columns; traffic tags. **Δ Best** text is banded by % of best × session type (Practice/Qualy/TT/Other: green ≤0.2%, yellow ≤0.5%; Race 2× those cutoffs; constants, not user-defined) |
| Compare | Distance-aligned SVG traces with one cursor (drag to zoom, double-click to reset) and **trace toggles** (Δ, speed, pedals, gear, RPM, clutch, steering, lat/long G, yaw). Corner table shows each lap’s absolute time through the corner plus Δ vs reference (+ = slower); click a row to select the corner. Brake chart shades ABS from the sim channel. |
| Re-import | Session header re-analyzes the outing’s IBT still on disk (`reimport_session_cmd`) |
| Fuel / tires | Fuel use, tire temps, and pressures (secondary section). Hidden unless the open workspace is one whole session |
| Insights | Session insights strip (stdev, sector gap, fuel vs median). Hidden unless the open workspace is one whole session |
| Filters | Backend categories (`lap_categories` / `match_laps`) remain; Lap Library filter authoring is not in this cut |

Phantom reset buckets and sticky duplicate lap times are cleaned in the analysis pipeline (and when loading older sessions). See [ANALYSIS.md](ANALYSIS.md).

### Corner detail and driver aids

The right column shows the selected corner, starting with the biggest loss and a one-line reading of the cause:

- **Technique** — for candidate and reference: ABS time, peak brake, trail-braking time, coasting time, and apex-to-full-throttle time (definitions in [ANALYSIS.md](ANALYSIS.md#corner-technique)).
- **Brake-point consistency** — a scatter of every complete, non-pit lap in the reference's sub-session: brake point relative to the reference (metres) against time through the corner. Candidate and reference are highlighted, and the header shows the spread. It shows how brake point and corner time vary together across clean laps, not that a later brake caused the time. Laps that lost over 3 s (spins, offs) are hidden and counted. A selection that is not one whole session uses every complete off-pit lap in that selection, including laps from other sub-sessions on that track.

The brake trace shades where **ABS** was active (`BrakeABSactive`), in each lap's color. ABS needs a session imported under schema v6; re-import older sessions for assist data. Cars without ABS show zero.

## Live

| Capability | Notes |
|------------|--------|
| Live monitor | Shared-memory telemetry snapshot + status |
| Leaderboard | Positions, best/last, gaps |
| Coach preview | Last coach message + widget preview |
| Audio coach | Rule engine priorities; every word is a clip from the active voice pack, made ahead of time (no speech synthesis at run time); two built-in generated voices |
| Test Coach | One-shot lap callout (lap number, lap time, delta) with the active pack; names any missing clips |
| Demo clock | Synthetic session clock / offline exercise |
| Metrics | Large lap, delta, last, best, position and fuel tiles |

## Overlays

| Capability | Notes |
|------------|-------|
| Widgets | One on/off switch per widget for monitor and headset |
| Monitor layout | Drag and resize widgets on a scaled screen (arrow keys move, Shift+arrow keys resize). **Apply layout** reopens running overlays |
| VR placement | Anchor, depth, position, tilt, size and opacity per widget |
| Recenter | Button, keyboard and wheel-button bindings |
| Native VR HUD | OpenXR API layer + shared memory (default `vrMode: native`) |
| Web HUD | HTTP server `:17342` for browser preview |
| Monitor overlays | Always-on-top transparent windows per enabled widget |
| Layer install / diagnostics | Registry stage, DLL presence, producer write age |

Overlay layout settings configure a **shared widget catalog** (coach / standings / relative / radar / track map). Enable once; place twice (`desktop*` for monitor windows, `vr*` for the headset). The Live page shows an in-app coach preview, and the Overlays page places each widget; the same slot config drives monitor, native VR, and the web HUD.

## Settings

Persisted via `get_settings` / `save_settings_cmd` (full write) or `patch_settings_cmd` (merge top-level keys). The **Settings** page covers MCP, appearance, and the audio coach: voice pack (picker with Spotter / Engineer progress, clone, zip import / export, WAV-folder import, linked folders), volume, pause between calls, low-fuel threshold, chatter level, fuel-call margin, radio beep, and every callout category. The Live page keeps quick toggles for common audio categories, and shows the active pack.

**MCP (Cursor)** — optional, **off by default**. When enabled, a read-only Streamable HTTP MCP server listens on `127.0.0.1` (default port `7847`, path `/mcp`) so Cursor can query local sessions/laps/compare/technique/consistency plus downsampled lap channel traces (`get_lap_traces`, default brake+throttle). Settings shows the connection URL while listening; nothing binds while the toggle is off. See [PRIVACY.md](PRIVACY.md).

## Voice Studio

Records and checks voice packs for the coach (see [VOICE_PACKS.md](VOICE_PACKS.md)).

| Capability | Notes |
|------------|--------|
| Record | Phrase checklist (missing / Spotter / Engineer filters), teleprompter, hold Space to record, auto-advance, mic picker and level meter |
| Take clean-up | Resample, high-pass, trim, noise gate, loudness normalize; clipping / quiet / length warnings; one-level undo per phrase |
| Preview | Preset callouts, a composer for any lap time / gap / fuel / incident value, and a Spotter playlist with pause / skip |
| Packs | New, clone, use for coach; the built-in packs are read-only |

## Track map

Circuit outline derived from IBT GPS as a quiet ribbon. Time mode tints each corner by time lost or gained; Pedals mode colors it from driver pedals; Lines mode draws both GPS paths with mild lateral exaggeration so on-track position reads, and Analyze starts in Time mode when comparing two laps, otherwise Lines when the laps have GPS. A start/finish line crosses the track at lap distance 0. Also used in the monitor overlay slot, Live preview, and the VR/OpenKneeboard `trackmap` layout.
