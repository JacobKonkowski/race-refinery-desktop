import { describe, expect, it } from "vitest";
import type { LapSummary, PersonalBest } from "../../shared/types";
import {
  defaultCandidateLap,
  defaultReferenceLap,
  groupBests,
  lapMark,
  lapNote,
  sectorMark,
} from "./lapMarks";
import { computeSessionStats } from "./sessionStats";

const lap = (id: number, lapTimeMs: number | null, over: Partial<LapSummary> = {}) =>
  ({
    id,
    lapNumber: id,
    sessionNum: 0,
    lapTimeMs,
    paceEligible: true,
    deltaBestOk: true,
    deltaSessionBestOk: true,
    onPitRoadStart: false,
    onPitRoadEnd: false,
    deltaToBestMs: 0,
    sectors: [],
    ...over,
  }) as unknown as LapSummary;

const sectors = (...times: number[]) => times.map((timeMs, i) => ({ sectorNum: i + 1, timeMs }));

describe("marks", () => {
  const a = lap(1, 60_000, { sectors: sectors(29_000, 31_000) });
  const b = lap(2, 59_500, { sectors: sectors(29_500, 30_000) });
  const bests = groupBests([a, b, lap(3, 1_000, { paceEligible: false })]);
  const pb = { lapId: 9, bestSectors: sectors(28_000, 30_000) } as PersonalBest;

  it("ignores laps that don't count", () => {
    expect(bests.lapMs).toBe(59_500);
  });

  it("prefers the all-time best over the session best", () => {
    expect(lapMark(b, bests, pb)).toBe("session");
    expect(lapMark(b, bests, { ...pb, lapId: 2 })).toBe("personal");
    expect(lapMark(a, bests, pb)).toBeNull();
    expect(sectorMark(a.sectors[0], a, bests, pb)).toBe("session");
    expect(sectorMark(b.sectors[1], b, bests, pb)).toBe("personal");
  });

  it("explains laps in a word", () => {
    expect(lapNote(lap(4, null, { onPitRoadStart: true }), null)).toBe("out lap");
    expect(lapNote(lap(5, 60_000, { paceEligible: false, deltaBestOk: false }), null)).toBe(
      "not clean",
    );
    expect(lapNote(lap(6, 60_000, { deltaToBestMs: 412 }), null)).toBe("+0.412");
    expect(lapNote(b, "personal")).toBe("PB");
  });
});

describe("default laps", () => {
  it("compares the newest clean lap of the same sub-session with the fastest", () => {
    const laps = [lap(1, 60_000), lap(2, 59_000), lap(3, 61_000), lap(4, 62_000, { sessionNum: 1 })];
    const ref = defaultReferenceLap(laps);
    expect(ref?.id).toBe(2);
    expect(defaultCandidateLap(laps, ref)?.id).toBe(3);
    expect(defaultCandidateLap([laps[1]], ref)).toBeNull();
    expect(defaultCandidateLap(laps, null)).toBeNull();
  });
});

describe("computeSessionStats", () => {
  it("does not stitch laps that miss a sector", () => {
    const whole = lap(1, 60_000, { sectors: sectors(29_000, 31_000) });
    const partial = lap(2, 59_000, { sectors: sectors(20_000) });
    expect(computeSessionStats([whole, partial]).theoreticalBestMs).toBe(60_000);
  });

  it("measures spread within the fastest lap's sub-session", () => {
    const laps = [lap(1, 60_000), lap(2, 60_200), lap(3, 90_000, { sessionNum: 1 })];
    const stats = computeSessionStats(laps);
    expect(stats.paceLapCount).toBe(2);
    expect(stats.consistencyMs).toBeCloseTo(100);
  });
});
