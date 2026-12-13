# Live telemetry

The live monitor connects to iRacing shared memory, builds a rich `LiveSnapshot`, emits UI events at 10 Hz, publishes VR shared memory at ~30 Hz, and can auto-import a recent IBT after disconnect.

---

## Connection loop

`LiveService` in [`lib.rs`](../crates/race-refinery-live/src/lib.rs):

1. `Pitwall::connect().await` — shared-memory connection
2. On failure: `Reconnecting` state with exponential backoff
3. On success: `Connected`; session intro for audio; sector boundaries from YAML
4. On disconnect: scan recent IBT for auto-import, reset snapshot

States (`LiveConnectionState`): `disconnected`, `waitingForSession`, `reconnecting`, `connected`, `error`.

---

## Dual subscriptions

| Stream | Rate | Purpose |
|--------|------|---------|
| `AnalysisFrame` | Max 10 Hz | Player lap, sectors, fuel, temps, lap dist, applied + raw pedals, GPS when present |
| `CarIdxFrame` | Max 4 Hz | All cars — positions, gaps, flags, pack |

`session_updates()` provides track/car name, sector boundaries, and driver roster (`competitors::build_roster`).

The snapshot carries the player's current `throttle`, `brake`, `lat`, and `lon`, plus driver pedals `throttle_raw`, `brake_raw`, `clutch`, `clutch_raw`, and `handbrake_raw` (`None` when the sim omits them).

---

## Sector tracking

`LiveTracker` ([`tracker.rs`](../crates/race-refinery-live/src/tracker.rs)) detects sector crossings by **lap distance %** edge crossing (aligned with post-session [`analysis/sectors.rs`](../crates/race-refinery-analysis/src/sectors.rs) / live [`sector_state.rs`](../crates/race-refinery-live/src/sector_state.rs)):

- Sector 0 at 0% is ignored
- Sector 3 completes at lap end (not only at a YAML boundary)
- **Mid-lap join** — current sector inferred from `lapDistPct`
- `pending_lap_sectors` — sectors completed on the lap being closed, shown on the live `sectors` list for the one snapshot after the lap change
- `finishedLap` — the lap that most recently ended (`lap`, and one `sectors` entry per sector with `completed` / `timeMs` set for those recorded), on every snapshot until the next lap ends; `null` before the first lap ends, after a session reset, and after the lap count goes back (a new session on the same track) until the next lap ends. It exists for readers slower than the 10 Hz loop: the coach polls every 250 ms and not while it speaks, so it would often miss the one snapshot that shows the last sector. The live list and the overlays are unchanged

**Timing.** Frames arrive at 10 Hz, so every crossing is worked out from the two frames either side of it, on lap distance: a sector boundary, and also the start/finish line. The line is where `LapDistPct` wraps, not the frame on which `Lap` changes. The last sector of a lap ends, and the first sector of the next begins, at that one time, so the sectors of a lap add up to the lap time. The sim gives the two in three orders:

- `Lap` changes on the frame where `LapDistPct` wraps: interpolated between that frame and the one before.
- `Lap` changes first, with the car still short of the line: extended from the last two frames to the line, when it is at most two frames' travel away.
- `LapDistPct` wraps a frame before `Lap` changes: the wrap `advance` already saw is used.

No line time is worked out across a gap of more than 1 s, a tow, a teleport or a regression; there the lap ends on the frame, and a lap whose start was not seen records no first sector.

**Sum check.** When the player's last lap time next changes after a lap whose sectors were all recorded, the live loop logs the sector sum, the lap time and the difference at `debug`, or at `warn` when they differ by more than 10 ms.

Live sector times feed the audio coach and overlay widgets.

---

## Field merge

`merge_car_idx` folds `CarIdxFrame` into the snapshot:

- **Leaderboard** — [`competitors.rs`](../crates/race-refinery-live/src/competitors.rs): positions, class, best/last lap, gap to player
- **Gaps** — `CarIdxF2Time` differences between adjacent cars (ahead/behind player)
- **Session deltas** — `LapDeltaToSessionBestLap`, `LapDeltaToSessionOptimalLap`
- **Pack** — [`pack.rs`](../crates/race-refinery-live/src/pack.rs) from `CarLeftRight` (Int32 enum)
- **Flags, incidents, fuel, session remain, pits open, on-track**

Traffic laps (side-by-side per `pack_state.is_traffic()`) accumulate for live coaching context.

---

## Event throttle

| Consumer | Rate | Mechanism |
|----------|------|-----------|
| React UI (`live-telemetry`, `live-status`) | ~10 Hz | 100 ms emit throttle in live loop |
| VR SHM (`Local\RaceRefineryVR`) | ~30 Hz | `vr/shm.rs` seqlock writer |
| Audio coach | 4 Hz effective | 250 ms poll in `AudioCoachService` |

UI can also poll `get_live_snapshot` on demand.

---

## Demo clock

`start_demo_clock` / `stop_demo_clock` drive a synthetic clock on the Live page for offline UI / SHM test-pattern checks without iRacing.

---

## Post-session IBT hook

After disconnect, scans `Documents/iRacing/telemetry/` for IBT files modified in the last **10 minutes** and imports them (same pipeline as manual import).

---

## VR shared memory

Compact `LiveSnapshot` mirror + per-widget placement written to `Local\RaceRefineryVR`. Layout defined in [`openxr-layer/include/race_refinery_vr_shm.h`](../openxr-layer/include/race_refinery_vr_shm.h). See [NATIVE_VR.md](NATIVE_VR.md).

---

## Related docs

- [COMPARISON.md](COMPARISON.md) — SDK fields used
- [AUDIO_COACH.md](AUDIO_COACH.md) — what the coach reads from the snapshot
- [DATA_MODEL.md](DATA_MODEL.md) — `LiveSnapshot` field groups
