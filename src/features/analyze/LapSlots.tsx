import { formatLapTime, formatShortDate } from "../../shared/format";
import type { LapSummary, PersonalBest } from "../../shared/types";

export type Slot = "a" | "b";

interface Props {
  candidate: LapSummary | null;
  reference: LapSummary | null;
  /** Set when B comes from another session. */
  referenceDate: string | null;
  pb: PersonalBest | null;
  sessionBest: LapSummary | null;
  theoreticalMs: number | null;
  armed: Slot;
  onArm: (slot: Slot) => void;
  onSessionBest: () => void;
  onPersonalBest: () => void;
}

/** The two laps being compared; the armed one is filled by the next lap click. */
export function LapSlots({
  candidate,
  reference,
  referenceDate,
  pb,
  sessionBest,
  theoreticalMs,
  armed,
  onArm,
  onSessionBest,
  onPersonalBest,
}: Props) {
  const solo = !candidate || !reference || candidate.id === reference.id;
  const gap =
    !solo && candidate.lapTimeMs != null && reference.lapTimeMs != null
      ? candidate.lapTimeMs - reference.lapTimeMs
      : null;
  const isPb = reference != null && pb?.lapId === reference.id;
  const isSessionBest = reference != null && sessionBest?.id === reference.id;
  const offerPb = pb != null && !isPb && pb.lapId !== sessionBest?.id;
  const offerSessionBest = sessionBest != null && !isSessionBest;

  return (
    <div className="an-slots">
      <button
        type="button"
        className={`an-slot a${armed === "a" ? " armed" : ""}`}
        aria-pressed={armed === "a"}
        title="Select, then click a lap"
        onClick={() => onArm("a")}
      >
        <span className="slot-badge a">A</span>
        <span className="an-slot-text">
          <span className="an-slot-label">
            {candidate ? `Compare · Lap ${candidate.lapNumber}` : "Compare · click a lap"}
          </span>
          <span className="an-slot-time mono">{formatLapTime(candidate?.lapTimeMs)}</span>
        </span>
      </button>
      <div className="an-slot-wrap">
        <button
          type="button"
          className={`an-slot b${armed === "b" ? " armed" : ""}`}
          aria-pressed={armed === "b"}
          title="Select, then click a lap"
          onClick={() => onArm("b")}
        >
          <span className="slot-badge b">B</span>
          <span className="an-slot-text">
            <span className="an-slot-label">
              {reference
                ? [
                    `Against · Lap ${reference.lapNumber}`,
                    isPb ? "All-time best" : isSessionBest ? "Session best" : "",
                    referenceDate ? formatShortDate(referenceDate) : "",
                  ]
                    .filter(Boolean)
                    .join(" · ")
                : "Against · click a lap"}
            </span>
            <span
              className={`an-slot-time mono ${
                isPb ? "best-personal" : isSessionBest ? "best-session" : ""
              }`}
            >
              {formatLapTime(reference?.lapTimeMs)}
            </span>
          </span>
        </button>
        {offerSessionBest || offerPb ? (
          <div className="an-slot-quick">
            {offerSessionBest ? (
              <button type="button" onClick={onSessionBest}>
                Use session best
              </button>
            ) : null}
            {offerPb ? (
              <button type="button" onClick={onPersonalBest}>
                Use all-time best
              </button>
            ) : null}
          </div>
        ) : null}
      </div>
      <div className="an-stat">
        <span className="an-slot-label">Gap</span>
        <span className={`an-slot-time mono ${gap == null ? "" : gap > 0 ? "slow" : "fast"}`}>
          {gap == null ? "—" : `${gap >= 0 ? "+" : "−"}${(Math.abs(gap) / 1000).toFixed(3)}`}
        </span>
      </div>
      <div className="an-stat" title="Best sectors of this session added up; not a driven lap">
        <span className="an-slot-label">Theoretical best</span>
        <span className="an-slot-time mono best-session">{formatLapTime(theoreticalMs)}</span>
      </div>
    </div>
  );
}
