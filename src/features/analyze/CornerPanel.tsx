import { useEffect, useMemo, useState } from "react";
import {
  ReferenceLine,
  ResponsiveContainer,
  Scatter,
  ScatterChart,
  Tooltip,
  XAxis,
  YAxis,
  type TooltipContentProps,
} from "recharts";
import { cornerConsistency } from "../../shared/api";
import { describeCorner, evidenceFromComparison } from "../../shared/cornerText";
import { deltaClass, formatDelta, formatShortDelta, formatSpeedKph } from "../../shared/format";
import type {
  CornerConsistency,
  CornerDelta,
  CornerTechnique,
  LapSummary,
} from "../../shared/types";
import { useThemeColors } from "./compareColors";
import { isCleanLap, matchConsistency, OFF_SCALE_MS, plottablePoints } from "./cornerConsistency";

interface Props {
  corner: CornerDelta;
  laps: LapSummary[];
  candidate: LapSummary;
  reference: LapSummary;
  traffic: boolean;
  /** Set when the scatter should stay inside one sub-session. */
  sessionNum: number | undefined;
}

function seconds(ms: number | null): string {
  return ms == null ? "—" : `${(ms / 1000).toFixed(2)} s`;
}

/** Candidate brake point against the reference: "12 m early". */
function brakePoint(m: number | null): string {
  if (m == null) return "—";
  const r = Math.round(m);
  if (Math.abs(r) < 2) return "same";
  return `${Math.abs(r)} m ${r > 0 ? "later" : "earlier"}`;
}

const TECHNIQUE: { label: string; title: string; value: (t: CornerTechnique) => string }[] = [
  {
    label: "Peak brake",
    title: "Highest brake pedal before the reference apex",
    value: (t) => (t.peakBrake == null ? "—" : `${Math.round(t.peakBrake * 100)} %`),
  },
  {
    label: "Trail braking",
    title: "From the last moment near peak brake to below 10%",
    value: (t) => seconds(t.trailBrakeMs),
  },
  { label: "Coasting", title: "Time with neither pedal pressed", value: (t) => seconds(t.coastMs) },
  {
    label: "Apex to full throttle",
    title: "From the lap's slowest point to full throttle",
    value: (t) => seconds(t.apexToThrottleMs),
  },
  {
    label: "ABS active",
    title: "Time ABS was reducing brake pressure",
    value: (t) => seconds(t.absMs),
  },
];

/** One corner: what cost the time, how each lap drove it, and every clean lap's brake point. */
export function CornerPanel({ corner, laps, candidate, reference, traffic, sessionNum }: Props) {
  return (
    <>
      <section className="an-card" aria-label={`Corner ${corner.number}`}>
        <div className="an-card-head">
          <h2 className="corner-title">Corner {corner.number}</h2>
          {traffic ? (
            <span className="pill traffic" title="Another car close by in this corner on lap A">
              traffic
            </span>
          ) : null}
          <span className="an-spacer" />
          <span className={`mono corner-delta ${deltaClass(corner.timeDeltaMs)}`}>
            {formatShortDelta(corner.timeDeltaMs)} s
          </span>
        </div>
        <p className="corner-said">{describeCorner(evidenceFromComparison(corner))}.</p>
        <table className="corner-facts">
          <thead>
            <tr>
              <th />
              <th className="a">A</th>
              <th className="b">B</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <td title="Where lap A started braking, against lap B">Brake point</td>
              <td>{brakePoint(corner.brakePointDeltaM)}</td>
              <td className="muted">{corner.brakePointDeltaM == null ? "—" : "ref"}</td>
            </tr>
            <tr>
              <td title="Slowest speed through the corner">Minimum speed</td>
              <td>{formatSpeedKph(corner.candidateMinSpeed)} km/h</td>
              <td>{formatSpeedKph(corner.referenceMinSpeed)} km/h</td>
            </tr>
            {TECHNIQUE.map((m) => (
              <tr key={m.label}>
                <td title={m.title}>{m.label}</td>
                <td>{m.value(corner.candidate)}</td>
                <td>{m.value(corner.reference)}</td>
              </tr>
            ))}
            <tr>
              <td title="Share of the difference before and after the apex">Entry / exit</td>
              <td colSpan={2}>
                {formatShortDelta(corner.entryDeltaMs)} / {formatShortDelta(corner.exitDeltaMs)} s
              </td>
            </tr>
          </tbody>
        </table>
        {corner.candidate.absMs == null || corner.reference.absMs == null ? (
          <p className="muted small">Re-import older sessions to see ABS.</p>
        ) : null}
      </section>
      <Consistency
        corner={corner}
        laps={laps}
        candidate={candidate}
        reference={reference}
        sessionNum={sessionNum}
      />
    </>
  );
}

type Loaded = { key: string; data: CornerConsistency[] } | { key: string; error: string };

interface ScatterDatum {
  x: number;
  y: number;
  lapNumber: number | null;
}

function Consistency({
  corner,
  laps,
  candidate,
  reference,
  sessionNum,
}: Omit<Props, "traffic">) {
  const colors = useThemeColors();
  const [loaded, setLoaded] = useState<Loaded | null>(null);

  // The candidate is always plotted, even if it isn't a clean lap.
  const ids = useMemo(() => {
    const clean = laps.filter((l) => isCleanLap(l, sessionNum)).map((l) => l.id);
    return [...new Set([...clean, candidate.id])];
  }, [laps, sessionNum, candidate.id]);
  const key = `${reference.id}:${ids.join(",")}`;

  useEffect(() => {
    let active = true;
    cornerConsistency(reference.id, ids)
      .then((data) => active && setLoaded({ key, data }))
      .catch((e) => active && setLoaded({ key, error: String(e) }));
    return () => {
      active = false;
    };
    // `key` covers the reference and the lap list.
  }, [key]);

  const ready = loaded?.key === key ? loaded : null;
  const match = ready && "data" in ready ? matchConsistency(corner, ready.data) : null;

  const series = useMemo(() => {
    if (!match) return null;
    const lapNumber = new Map(laps.map((l) => [l.id, l.lapNumber]));
    lapNumber.set(reference.id, reference.lapNumber);
    const { shown, offScale } = plottablePoints(match.points);
    const others: ScatterDatum[] = [];
    const a: ScatterDatum[] = [];
    const b: ScatterDatum[] = [];
    for (const p of shown) {
      const datum = {
        x: Math.round(p.brakeOffsetM ?? 0),
        y: +p.timeDeltaMs.toFixed(0),
        lapNumber: lapNumber.get(p.lapId) ?? null,
      };
      if (p.lapId === candidate.id) a.push(datum);
      else if (p.lapId === reference.id) b.push(datum);
      else others.push(datum);
    }
    return { others, a, b, offScale };
  }, [match, laps, candidate.id, reference.id, reference.lapNumber]);

  const plotted = series ? series.others.length + series.a.length + series.b.length : 0;

  return (
    <section className="an-card" aria-label="Brake point across laps">
      <h2 className="section-title">Brake point across clean laps</h2>
      {!ready ? (
        <p className="muted small">Loading laps…</p>
      ) : "error" in ready ? (
        <p className="slow small">{ready.error}</p>
      ) : !series || plotted < 2 ? (
        <p className="muted small">Not enough clean laps braking here to compare.</p>
      ) : (
        <>
          <div className="corner-scatter">
            <ResponsiveContainer width="100%" height="100%">
              <ScatterChart
                accessibilityLayer={false}
                margin={{ top: 8, right: 10, bottom: 0, left: -14 }}
              >
                <XAxis
                  type="number"
                  dataKey="x"
                  domain={["auto", "auto"]}
                  stroke={colors.chartZero}
                  tick={{ fill: colors.chartTick, fontSize: 11 }}
                  tickFormatter={(v) => `${v > 0 ? "+" : ""}${v} m`}
                />
                <YAxis
                  type="number"
                  dataKey="y"
                  width={56}
                  stroke={colors.chartZero}
                  tick={{ fill: colors.chartTick, fontSize: 11 }}
                  tickFormatter={(v) => formatShortDelta(v)}
                />
                <ReferenceLine x={0} stroke={colors.chartZero} strokeDasharray="4 4" />
                <ReferenceLine y={0} stroke={colors.chartZero} strokeDasharray="4 4" />
                <Tooltip content={ScatterTip} />
                <Scatter data={series.others} fill={colors.chartTick} isAnimationActive={false} />
                <Scatter data={series.b} fill={colors.reference} isAnimationActive={false} />
                <Scatter data={series.a} fill={colors.candidate} isAnimationActive={false} />
              </ScatterChart>
            </ResponsiveContainer>
          </div>
          <p className="muted small">
            {match?.brakeSpreadM != null
              ? `Brake point varies by ±${Math.round(match.brakeSpreadM)} m over ${plotted} laps. `
              : ""}
            Right is later braking than B; up is slower.
            {series.offScale > 0
              ? ` ${series.offScale} hidden, over ${OFF_SCALE_MS / 1000} s off.`
              : ""}
          </p>
        </>
      )}
    </section>
  );
}

function ScatterTip({ active, payload }: TooltipContentProps) {
  const d = payload?.[0]?.payload as ScatterDatum | undefined;
  if (!active || !d) return null;
  const brake =
    d.x === 0 ? "same brake point" : `braked ${Math.abs(d.x)} m ${d.x > 0 ? "later" : "earlier"}`;
  return (
    <div className="scatter-tip">
      <div>{d.lapNumber != null ? `Lap ${d.lapNumber}` : "Lap"}</div>
      <div className="muted">
        {brake}, {formatDelta(d.y)} s
      </div>
    </div>
  );
}
