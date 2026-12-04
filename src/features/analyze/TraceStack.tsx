import { useMemo, useState } from "react";
import { formatDelta } from "../../shared/format";
import type { AlignedPoint, AssistSpan, LapComparison } from "../../shared/types";
import { useThemeColors } from "./compareColors";
import { defaultTraceVisibility, TRACE_TOGGLES, type TraceToggleKey } from "./compareTraces";
import { TraceChart, type TraceBand, type TraceLine, type TraceMarker } from "./TraceChart";
import { FULL_LAP, type Range } from "./traceMath";

const G = 9.80665;
const DEG = 180 / Math.PI;
const PCT: Range = [-4, 104];

type Pick_ = (p: AlignedPoint) => number | null;

interface Channel {
  key: TraceToggleKey;
  title: string;
  height: number;
  a: Pick_;
  b: Pick_;
  scale: number;
  digits: number;
  yRange?: Range;
  zeroLine?: boolean;
  step?: boolean;
}

const CHANNELS: Channel[] = [
  { key: "speed", title: "Speed, km/h", height: 190, a: (p) => p.candidateSpeed, b: (p) => p.referenceSpeed, scale: 3.6, digits: 0 },
  { key: "throttle", title: "Throttle, %", height: 90, a: (p) => p.candidateThrottle, b: (p) => p.referenceThrottle, scale: 100, digits: 0, yRange: PCT },
  { key: "brake", title: "Brake, %", height: 90, a: (p) => p.candidateBrake, b: (p) => p.referenceBrake, scale: 100, digits: 0, yRange: PCT },
  { key: "gear", title: "Gear", height: 80, a: (p) => p.candidateGear, b: (p) => p.referenceGear, scale: 1, digits: 0, step: true },
  { key: "rpm", title: "RPM", height: 90, a: (p) => p.candidateRpm, b: (p) => p.referenceRpm, scale: 1, digits: 0 },
  { key: "steering", title: "Steering, °", height: 90, a: (p) => p.candidateSteering, b: (p) => p.referenceSteering, scale: DEG, digits: 0, zeroLine: true },
  { key: "clutch", title: "Clutch, %", height: 80, a: (p) => p.candidateClutch, b: (p) => p.referenceClutch, scale: 100, digits: 0, yRange: PCT },
  { key: "latG", title: "Lateral G", height: 90, a: (p) => p.candidateLatAccel, b: (p) => p.referenceLatAccel, scale: 1 / G, digits: 2, zeroLine: true },
  { key: "longG", title: "Longitudinal G", height: 90, a: (p) => p.candidateLongAccel, b: (p) => p.referenceLongAccel, scale: 1 / G, digits: 2, zeroLine: true },
  { key: "yaw", title: "Yaw rate, °/s", height: 90, a: (p) => p.candidateYawRate, b: (p) => p.referenceYawRate, scale: DEG, digits: 0, zeroLine: true },
];

interface Props {
  comparison: LapComparison;
  /** One lap on its own: no gap trace and no A line. */
  solo: boolean;
  /** e.g. "Lap 14". */
  labelA: string;
  labelB: string;
  view: Range;
  onView: (view: Range) => void;
  cursor: number | null;
  onCursor: (x: number | null) => void;
}

/** Stacked channels with one shared cursor and zoom. */
export function TraceStack({
  comparison,
  solo,
  labelA,
  labelB,
  view,
  onView,
  cursor,
  onCursor,
}: Props) {
  const colors = useThemeColors();
  const [visible, setVisible] = useState(defaultTraceVisibility);
  const series = comparison.series;

  const xs = useMemo(() => series.map((p) => p.distPct), [series]);
  const gap = useMemo<TraceLine[]>(
    () => [{ label: "Δ", color: colors.text, values: series.map((p) => p.cumulativeDeltaMs) }],
    [series, colors.text],
  );
  const lines = useMemo(() => {
    const out = {} as Record<TraceToggleKey, TraceLine[]>;
    for (const c of CHANNELS) {
      const values = (pick: Pick_) =>
        series.map((p) => {
          const v = pick(p);
          return v == null ? null : v * c.scale;
        });
      const b: TraceLine = {
        label: "B",
        color: colors.reference,
        values: values(c.b),
        dashed: !solo,
      };
      out[c.key] = solo
        ? [b]
        : [{ label: "A", color: colors.candidate, values: values(c.a) }, b];
    }
    return out;
  }, [series, colors.candidate, colors.reference, solo]);

  const absBands = useMemo<TraceBand[]>(
    () =>
      comparison.assists
        .filter((s: AssistSpan) => s.kind === "abs" && (!solo || s.lap === "reference"))
        .map((s) => ({
          from: s.startPct,
          to: s.endPct,
          color: s.lap === "candidate" ? colors.candidate : colors.reference,
        })),
    [comparison.assists, solo, colors.candidate, colors.reference],
  );
  const traffic = useMemo<TraceMarker[]>(
    () => [
      ...(solo ? [] : comparison.candidateTraffic).map((t) => ({
        at: t.distPct,
        color: colors.candidate,
      })),
      ...comparison.referenceTraffic.map((t) => ({ at: t.distPct, color: colors.reference })),
    ],
    [comparison.candidateTraffic, comparison.referenceTraffic, solo, colors.candidate, colors.reference],
  );

  const zoomed = view[0] > 0 || view[1] < 1;
  const common = {
    xs,
    view,
    corners: comparison.corners,
    cursor,
    onCursor,
    onZoom: onView,
    onResetZoom: () => onView(FULL_LAP),
  };
  const toggles = solo ? TRACE_TOGGLES.filter((t) => t.key !== "delta") : TRACE_TOGGLES;

  return (
    <section className="an-card" aria-label="Traces">
      <div className="an-card-head">
        <h2 className="section-title">Traces</h2>
        {solo ? null : (
          <span className="trace-key">
            <span className="trace-key-line" style={{ borderColor: colors.candidate }} />A · {labelA}
          </span>
        )}
        <span className="trace-key">
          <span
            className={`trace-key-line${solo ? "" : " dashed"}`}
            style={{ borderColor: colors.reference }}
          />
          B · {labelB}
        </span>
        <span className="an-spacer" />
        <button
          type="button"
          className="btn btn-sm"
          disabled={!zoomed}
          title="Drag across a trace to zoom; double-click to reset"
          onClick={() => onView(FULL_LAP)}
        >
          Reset zoom
        </button>
      </div>
      <div className="trace-toggles" role="group" aria-label="Channels">
        {toggles.map((t) => (
          <button
            key={t.key}
            type="button"
            className={`trace-toggle${visible[t.key] ? " on" : ""}`}
            aria-pressed={visible[t.key]}
            onClick={() => setVisible((v) => ({ ...v, [t.key]: !v[t.key] }))}
          >
            {t.label}
          </button>
        ))}
      </div>

      {!solo && visible.delta && comparison.timing != null ? (
        <TraceChart
          {...common}
          title="Time gap, A − B"
          note={comparison.timing === "estimated" ? "estimated" : "down is time lost"}
          lines={gap}
          height={100}
          format={formatGap}
          zeroLine
          gainLoss
          markers={traffic}
        />
      ) : null}
      {CHANNELS.filter((c) => visible[c.key]).map((c) => (
        <TraceChart
          {...common}
          key={c.key}
          title={c.title}
          note={c.key === "brake" && absBands.length > 0 ? "shaded where ABS is active" : undefined}
          lines={lines[c.key]}
          height={c.height}
          format={FORMATS[c.digits]}
          yRange={c.yRange}
          zeroLine={c.zeroLine}
          step={c.step}
          bands={c.key === "brake" ? absBands : undefined}
          markers={c.key === "speed" ? traffic : undefined}
        />
      ))}
      <CornerAxis comparison={comparison} view={view} />
    </section>
  );
}

const formatGap = (ms: number) => `${formatDelta(ms)} s`;
const FORMATS: Record<number, (v: number) => string> = {
  0: (v) => String(Math.round(v)),
  2: (v) => v.toFixed(2),
};

/** Corner numbers under the traces, skipping ones that would collide. */
function CornerAxis({ comparison, view }: { comparison: LapComparison; view: Range }) {
  const span = view[1] - view[0];
  let lastPct = -Infinity;
  const shown = comparison.corners.filter((c) => {
    const pct = (c.apexPct - view[0]) / span;
    if (pct < 0 || pct > 1 || pct - lastPct < 0.04) return false;
    lastPct = pct;
    return true;
  });
  return (
    <div className="trace-axis" aria-hidden>
      {shown.map((c) => (
        <span key={c.number} style={{ left: `${((c.apexPct - view[0]) / span) * 100}%` }}>
          C{c.number}
        </span>
      ))}
    </div>
  );
}
