/** Plain-language reading of what cost time in a corner. */
import type { CornerCause, CornerDelta, DebriefCorner } from "./types";

/** Differences under this read as level. */
const LEVEL_MS = 30;
const MIN_SPEED_KPH = 1;

export interface CornerEvidence {
  deltaMs: number;
  cause: CornerCause | null;
  /** Negative = braked earlier. */
  brakeM: number | null;
  /** Positive = full throttle later. */
  throttleM: number | null;
  coastMs: number;
  /** m/s; negative = slower. */
  minSpeed: number | null;
}

export function evidenceFromComparison(c: CornerDelta): CornerEvidence {
  return {
    deltaMs: c.timeDeltaMs,
    cause: c.cause,
    brakeM: c.brakePointDeltaM,
    throttleM: c.throttlePointDeltaM,
    coastMs: c.candidate.coastMs - c.reference.coastMs,
    minSpeed:
      c.candidateMinSpeed != null && c.referenceMinSpeed != null
        ? c.candidateMinSpeed - c.referenceMinSpeed
        : null,
  };
}

export function evidenceFromDebrief(c: DebriefCorner): CornerEvidence {
  return {
    deltaMs: c.lossMs,
    cause: c.cause,
    brakeM: c.brakeOffsetM,
    throttleM: c.throttleOffsetM,
    coastMs: c.coastDeltaMs,
    minSpeed: c.minSpeedDelta,
  };
}

/** Null when the difference rounds to nothing. */
function apexText(minSpeed: number | null): string | null {
  if (minSpeed == null) return null;
  const kph = Math.round(Math.abs(minSpeed * 3.6));
  if (kph < MIN_SPEED_KPH) return null;
  return `${kph} km/h ${minSpeed < 0 ? "slower" : "faster"} at the apex`;
}

const metres = (m: number | null) => `${Math.round(Math.abs(m ?? 0))} m`;

/** One short sentence without a subject, e.g. `Braked 12 m earlier and 5 km/h slower at the apex`. */
export function describeCorner(e: CornerEvidence): string {
  const apex = apexText(e.minSpeed);
  const slowerApex = e.minSpeed != null && e.minSpeed < 0 ? apex : null;
  switch (e.cause) {
    case "earlyBrake":
      return `Braked ${metres(e.brakeM)} earlier${slowerApex ? `, ${slowerApex}` : ""}`;
    case "lateBrake":
      return `Braked ${metres(e.brakeM)} later, then ${slowerApex ?? "slow at the apex"}`;
    case "coasting":
      return `Coasted ${(e.coastMs / 1000).toFixed(1)} s longer${slowerApex ? `, ${slowerApex}` : ""}`;
    case "lowMinSpeed":
      return slowerApex ?? "Slower at the apex";
    case "lateThrottle":
      return `Full throttle ${metres(e.throttleM)} later${slowerApex ? `, ${slowerApex}` : ""}`;
    default:
      if (e.deltaMs >= LEVEL_MS) return "No single clear cause";
      if (e.deltaMs <= -LEVEL_MS) {
        return apex && e.minSpeed! > 0 ? `Gained time, ${apex}` : "Gained time here";
      }
      return "About level";
  }
}
