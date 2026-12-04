import { useEffect, useMemo, useState } from "react";
import { getLapTraces } from "../../shared/api";
import { useThemeColors } from "../../shared/ThemeProvider";
import { hasRacingLine } from "../../shared/trackMap";
import type { CornerDelta, LapSummary, TracePoint, TrackOutline } from "../../shared/types";
import { TrackMapWidget } from "../../widgets";
import type { TrackMapMode } from "../../widgets";
import { compareMode } from "./compareMode";

interface Props {
  outline: TrackOutline | null;
  track: string;
  candidate: LapSummary | null;
  reference: LapSummary | null;
  /** Corners of the current comparison; empty when there is only one lap. */
  corners: CornerDelta[];
  /** Lap fraction under the pointer on the traces. */
  highlightPct: number | null;
  /** Corner the map should zoom to; `seq` changes on every request. */
  focus: { pct: number; seq: number } | null;
}

const MODE_LABELS: Record<TrackMapMode, string> = {
  loss: "Time",
  compare: "Lines",
  pedal: "Pedals",
};

/**
 * Track map for the compared laps: where time went, racing lines, or pedal
 * zones. Shows the first of those with data unless the user picks one.
 */
export function TrackMapPanel({
  outline,
  track,
  candidate,
  reference,
  corners,
  highlightPct,
  focus,
}: Props) {
  const [picked, setPicked] = useState<TrackMapMode | null>(null);
  const [traces, setTraces] = useState<Record<number, TracePoint[]>>({});
  const colors = useThemeColors();

  const solo = compareMode(candidate, reference) === "solo";
  // Solo (B only, or A === B): one line — don't pass the same lap twice.
  const lineCandidate = solo ? null : candidate;
  const pedalLap = candidate ?? reference;

  useEffect(() => setPicked(null), [track]);

  const candidateId = candidate?.id ?? null;
  const referenceId = reference?.id ?? null;

  useEffect(() => {
    const ids = [...new Set([candidateId, referenceId].filter((id): id is number => id != null))];
    if (ids.length === 0) {
      setTraces({});
      return;
    }
    let active = true;
    getLapTraces(ids)
      .then((loaded) => {
        if (active) setTraces(Object.fromEntries(loaded.map((t) => [t.lapId, t.points])));
      })
      .catch(() => {
        if (active) setTraces({});
      });
    return () => {
      active = false;
    };
  }, [candidateId, referenceId]);

  const pointsOf = (lap: LapSummary | null) => (lap == null ? null : (traces[lap.id] ?? null));
  const referencePoints = pointsOf(reference);
  const candidatePoints = pointsOf(lineCandidate);
  const linesAvailable =
    hasRacingLine(outline, referencePoints) || hasRacingLine(outline, candidatePoints);
  const available: Record<TrackMapMode, boolean> = {
    loss: corners.length > 0,
    compare: linesAvailable,
    pedal: true,
  };
  const mode: TrackMapMode =
    picked && available[picked]
      ? picked
      : available.loss
        ? "loss"
        : available.compare
          ? "compare"
          : "pedal";

  const deltas = useMemo(
    () => corners.map((c) => ({ from: c.entryPct, to: c.exitPct, deltaMs: c.timeDeltaMs })),
    [corners],
  );

  return (
    <section className="an-card" aria-label="Track map">
      <div className="an-card-head">
        <h2 className="section-title">Track</h2>
        <span className="an-spacer" />
        <div className="seg" role="group" aria-label="Map view">
          {(Object.keys(MODE_LABELS) as TrackMapMode[]).map((m) => (
            <button
              key={m}
              type="button"
              className={mode === m ? "on" : ""}
              aria-pressed={mode === m}
              disabled={!available[m]}
              title={
                available[m]
                  ? undefined
                  : m === "loss"
                    ? "Compare two laps to see time by corner"
                    : "Needs a lap with GPS; re-import this session's IBT"
              }
              onClick={() => setPicked(m)}
            >
              {MODE_LABELS[m]}
            </button>
          ))}
        </div>
      </div>
      <div className="an-map">
        <TrackMapWidget
          outline={outline}
          candidateTraces={
            mode === "compare" ? candidatePoints : mode === "pedal" ? pointsOf(pedalLap) : null
          }
          referenceTraces={mode === "compare" ? referencePoints : null}
          mode={mode}
          cornerDeltas={mode === "loss" ? deltas : undefined}
          highlightPct={highlightPct}
          interactive
          focusPct={focus?.pct ?? null}
          focusSeq={focus?.seq}
        />
      </div>
      <p className="muted small an-map-legend">
        {mode === "loss" ? (
          <>
            <Swatch color={colors.slow} /> A lost time <Swatch color={colors.fast} /> A gained
          </>
        ) : mode === "pedal" ? (
          <>
            <Swatch color={colors.pedalBrake} /> Brake <Swatch color={colors.pedalThrottle} />{" "}
            Throttle <Swatch color={colors.pedalCoast} /> Coast
            {pedalLap ? ` · Lap ${pedalLap.lapNumber}` : ""}
          </>
        ) : (
          <>
            {lineCandidate ? (
              <>
                <Swatch color={colors.mapCandidate} /> A{" "}
              </>
            ) : null}
            <Swatch color={colors.mapReference} /> B
          </>
        )}
        <span className="an-map-help">Scroll to zoom, drag to pan</span>
      </p>
    </section>
  );
}

function Swatch({ color }: { color: string }) {
  return <span className="swatch" style={{ background: color }} aria-hidden />;
}
