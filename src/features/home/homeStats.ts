import { isCleanLap } from "../analyze/cornerConsistency";
import { byNewest } from "../../shared/sessionPicker";
import type { LapSummary, PersonalBest, SessionSummary } from "../../shared/types";

export function newestSession(sessions: SessionSummary[]): SessionSummary | null {
  return [...sessions].sort(byNewest)[0] ?? null;
}

export function findPersonalBest(
  bests: PersonalBest[],
  session: Pick<SessionSummary, "track" | "car">,
): PersonalBest | null {
  return bests.find((b) => b.track === session.track && b.car === session.car) ?? null;
}

export type BestLapNote =
  | { kind: "first" }
  | { kind: "newBest"; gainMs: number }
  | { kind: "offBest"; gapMs: number };

/** How a session's best lap sits against every other session on that track and car. */
export function bestLapNote(
  session: SessionSummary,
  pb: PersonalBest | null,
): BestLapNote | null {
  if (session.bestLapMs == null || !pb) return null;
  const others = pb.sessions
    .filter((s) => s.sessionId !== session.id)
    .map((s) => s.bestLapMs);
  if (others.length === 0) return { kind: "first" };
  const best = Math.min(...others);
  return session.bestLapMs < best
    ? { kind: "newBest", gainMs: best - session.bestLapMs }
    : { kind: "offBest", gapMs: session.bestLapMs - best };
}

/** Median fuel over complete laps that never touched pit road. */
export function medianFuel(laps: LapSummary[]): number | null {
  const used = laps
    .filter((l) => isCleanLap(l) && l.paceEligible && l.fuelUsed != null && l.fuelUsed > 0)
    .map((l) => l.fuelUsed!)
    .sort((a, b) => a - b);
  if (used.length === 0) return null;
  const mid = Math.floor(used.length / 2);
  return used.length % 2 === 0 ? (used[mid - 1] + used[mid]) / 2 : used[mid];
}

/** SVG polyline for a best-lap trend: newest on the right, faster is lower. */
export function trendPoints(values: number[], width: number, height: number, pad = 3): string {
  if (values.length === 0) return "";
  const min = Math.min(...values);
  const span = Math.max(...values) - min || 1;
  const step = values.length > 1 ? (width - pad * 2) / (values.length - 1) : 0;
  return values
    .map((v, i) => {
      const x = values.length > 1 ? pad + i * step : width - pad;
      const y = height - pad - ((v - min) / span) * (height - pad * 2);
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");
}
