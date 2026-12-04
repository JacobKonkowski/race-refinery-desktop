import { describe, expect, it } from "vitest";
import type { LapSummary, PersonalBest, SessionSummary } from "../../shared/types";
import { bestLapNote, medianFuel, newestSession, trendPoints } from "./homeStats";

const session = (id: number, date: string, best: number | null = null) =>
  ({ id, sessionDate: date, bestLapMs: best, track: "Spa", car: "GT3" }) as SessionSummary;

const pb = (...times: [number, number][]) =>
  ({
    track: "Spa",
    car: "GT3",
    sessions: times.map(([sessionId, bestLapMs]) => ({ sessionId, bestLapMs, sessionDate: "" })),
  }) as PersonalBest;

describe("newestSession", () => {
  it("goes by when it was driven, not by id", () => {
    const list = [session(9, "2026-01-01"), session(2, "2026-03-01")];
    expect(newestSession(list)?.id).toBe(2);
    expect(newestSession([])).toBeNull();
  });
});

describe("bestLapNote", () => {
  it("compares with the other sessions only", () => {
    const s = session(2, "", 90_000);
    expect(bestLapNote(s, pb([2, 90_000]))).toEqual({ kind: "first" });
    expect(bestLapNote(s, pb([1, 90_200], [2, 90_000]))).toEqual({ kind: "newBest", gainMs: 200 });
    expect(bestLapNote(s, pb([1, 89_500], [2, 90_000]))).toEqual({ kind: "offBest", gapMs: 500 });
    expect(bestLapNote(session(3, ""), pb([1, 1]))).toBeNull();
  });
});

describe("medianFuel", () => {
  it("ignores pit laps and partial laps", () => {
    const lap = (fuelUsed: number, over: Partial<LapSummary> = {}) =>
      ({
        fuelUsed,
        paceEligible: true,
        onPitRoadStart: false,
        onPitRoadEnd: false,
        lapDistPctMin: 0,
        lapDistPctMax: 1,
        ...over,
      }) as LapSummary;
    expect(
      medianFuel([
        lap(2.8),
        lap(3),
        lap(9, { onPitRoadEnd: true }),
        lap(0.4, { lapDistPctMin: 0.6 }),
      ]),
    ).toBeCloseTo(2.9);
    expect(medianFuel([])).toBeNull();
  });
});

describe("trendPoints", () => {
  it("puts the fastest lap lowest and the newest on the right", () => {
    expect(trendPoints([100, 90], 100, 20)).toBe("3.0,3.0 97.0,17.0");
    expect(trendPoints([90], 100, 20)).toBe("97.0,17.0");
  });
});
