import type { LapSummary, PersonalBest, SectorTime } from "../../shared/types";

/** Timing-screen colors: green = all-time best, purple = best of the session. */
export type BestMark = "personal" | "session" | null;

/** Times are stored as floats; equal means within half a millisecond. */
const SAME_MS = 0.5;
const same = (a: number, b: number) => Math.abs(a - b) <= SAME_MS;

export interface GroupBests {
  lapMs: number | null;
  sectors: Map<number, number>;
}

/** Fastest pace-eligible lap and sectors in a group of laps. */
export function groupBests(laps: LapSummary[]): GroupBests {
  const sectors = new Map<number, number>();
  let lapMs: number | null = null;
  for (const lap of laps) {
    if (!lap.paceEligible) continue;
    if (lap.lapTimeMs != null && (lapMs == null || lap.lapTimeMs < lapMs)) lapMs = lap.lapTimeMs;
    for (const s of lap.sectors) {
      const prev = sectors.get(s.sectorNum);
      if (prev == null || s.timeMs < prev) sectors.set(s.sectorNum, s.timeMs);
    }
  }
  return { lapMs, sectors };
}

export function lapMark(lap: LapSummary, bests: GroupBests, pb: PersonalBest | null): BestMark {
  if (!lap.paceEligible || lap.lapTimeMs == null) return null;
  if (pb && lap.id === pb.lapId) return "personal";
  return bests.lapMs != null && same(lap.lapTimeMs, bests.lapMs) ? "session" : null;
}

export function sectorMark(
  sector: SectorTime,
  lap: LapSummary,
  bests: GroupBests,
  pb: PersonalBest | null,
): BestMark {
  if (!lap.paceEligible) return null;
  const allTime = pb?.bestSectors.find((s) => s.sectorNum === sector.sectorNum);
  if (allTime && same(allTime.timeMs, sector.timeMs)) return "personal";
  const best = bests.sectors.get(sector.sectorNum);
  return best != null && same(best, sector.timeMs) ? "session" : null;
}

/** Fastest pace-eligible lap: the default lap to compare against. */
export function defaultReferenceLap(laps: LapSummary[]): LapSummary | null {
  return laps
    .filter((l) => l.paceEligible && l.lapTimeMs != null)
    .reduce<LapSummary | null>(
      (best, l) => (best == null || l.lapTimeMs! < best.lapTimeMs! ? l : best),
      null,
    );
}

/** Newest clean lap from the reference's sub-session: the default lap to study. */
export function defaultCandidateLap(
  laps: LapSummary[],
  reference: LapSummary | null,
): LapSummary | null {
  if (!reference) return null;
  const clean = laps.filter(
    (l) => l.id !== reference.id && l.sessionNum === reference.sessionNum && l.paceEligible,
  );
  return clean[clean.length - 1] ?? null;
}

/** Why a lap isn't representative, or how far off the best it was. */
export function lapNote(lap: LapSummary, mark: BestMark): string {
  if (lap.onPitRoadStart && lap.onPitRoadEnd) return "pit";
  if (lap.onPitRoadStart) return "out lap";
  if (lap.onPitRoadEnd) return "in lap";
  if (mark === "personal") return "PB";
  if (!lap.paceEligible) {
    return lap.deltaBestOk === null && lap.deltaSessionBestOk === null ? "" : "not clean";
  }
  if (mark === "session") return "best";
  if (lap.deltaToBestMs == null) return "";
  return `+${(Math.max(0, lap.deltaToBestMs) / 1000).toFixed(3)}`;
}
