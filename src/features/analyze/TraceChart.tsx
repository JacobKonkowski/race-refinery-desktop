import { memo, useId, useMemo, useRef, useState, type PointerEvent } from "react";
import type { CornerDelta } from "../../shared/types";
import {
  areaPath,
  clampZoom,
  linePath,
  nearestIndex,
  plotX,
  plotY,
  visibleYRange,
  type PlotBox,
  type Range,
} from "./traceMath";

/** Drawing units; the SVG stretches to its box and strokes don't scale. */
const WIDTH = 1000;
const HEIGHT = 100;
/** A drag shorter than this (px) is a click. */
const DRAG_MIN_PX = 6;

export interface TraceLine {
  label: string;
  color: string;
  values: (number | null)[];
  dashed?: boolean;
}

/** A shaded stretch of lap distance (e.g. ABS active). */
export interface TraceBand {
  from: number;
  to: number;
  color: string;
}

export interface TraceMarker {
  at: number;
  color: string;
}

interface Props {
  title: string;
  xs: number[];
  lines: TraceLine[];
  view: Range;
  height: number;
  format: (v: number) => string;
  yRange?: Range;
  zeroLine?: boolean;
  step?: boolean;
  /** Shade a single gain/loss line against zero, with losses drawn downward. */
  gainLoss?: boolean;
  corners: CornerDelta[];
  bands?: TraceBand[];
  markers?: TraceMarker[];
  note?: string;
  cursor: number | null;
  onCursor: (x: number | null) => void;
  onZoom: (view: Range) => void;
  onResetZoom: () => void;
}

/** One channel against lap distance. Drag to zoom, double-click to reset. */
export function TraceChart(props: Props) {
  const { title, xs, lines, view, height, format, cursor, onCursor, onZoom, onResetZoom } = props;
  const plotRef = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<{ from: number; to: number; startPx: number } | null>(null);

  const at = (e: PointerEvent) => {
    const rect = plotRef.current!.getBoundingClientRect();
    const t = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
    return view[0] + t * (view[1] - view[0]);
  };
  const left = (x: number) => `${((x - view[0]) / (view[1] - view[0])) * 100}%`;

  const index = cursor == null ? -1 : nearestIndex(xs, cursor);
  const inView = cursor != null && cursor >= view[0] && cursor <= view[1];

  return (
    <div className="trace">
      <div className="trace-head">
        <span>
          {title}
          {props.note ? <span className="trace-note"> · {props.note}</span> : null}
        </span>
        <span className="mono trace-readout">
          {index >= 0
            ? lines.map((l) => (
                <span key={l.label} style={{ color: l.color }}>
                  {l.label} {l.values[index] == null ? "—" : format(l.values[index]!)}
                </span>
              ))
            : null}
        </span>
      </div>
      <div
        ref={plotRef}
        className="trace-plot"
        style={{ height }}
        onPointerDown={(e) => {
          if (e.button !== 0) return;
          e.currentTarget.setPointerCapture(e.pointerId);
          const x = at(e);
          setDrag({ from: x, to: x, startPx: e.clientX });
        }}
        onPointerMove={(e) => {
          const x = at(e);
          onCursor(x);
          setDrag((d) => (d ? { ...d, to: x } : d));
        }}
        onPointerUp={(e) => {
          if (drag && Math.abs(e.clientX - drag.startPx) >= DRAG_MIN_PX) {
            onZoom(clampZoom(drag.from, at(e)));
          }
          setDrag(null);
        }}
        onPointerCancel={() => setDrag(null)}
        onPointerLeave={() => onCursor(null)}
        onDoubleClick={onResetZoom}
      >
        <Plot {...plotProps(props)} />
        {drag ? (
          <div
            className="trace-selection"
            style={{
              left: left(Math.min(drag.from, drag.to)),
              width: `${(Math.abs(drag.to - drag.from) / (view[1] - view[0])) * 100}%`,
            }}
          />
        ) : null}
        {inView ? <div className="trace-cursor" style={{ left: left(cursor) }} /> : null}
      </div>
    </div>
  );
}

type PlotProps = Pick<
  Props,
  | "title"
  | "xs"
  | "lines"
  | "view"
  | "yRange"
  | "zeroLine"
  | "step"
  | "gainLoss"
  | "corners"
  | "bands"
  | "markers"
  | "format"
>;

function plotProps(p: Props): PlotProps {
  const { title, xs, lines, view, yRange, zeroLine, step, gainLoss, corners, bands, markers, format } =
    p;
  return { title, xs, lines, view, yRange, zeroLine, step, gainLoss, corners, bands, markers, format };
}

/** Everything except the cursor, so hovering never redraws the traces. */
const Plot = memo(function Plot({
  title,
  xs,
  lines,
  view,
  yRange,
  zeroLine,
  step,
  gainLoss,
  corners,
  bands,
  markers,
  format,
}: PlotProps) {
  const clipId = useId();
  const box: PlotBox = useMemo(
    () => ({
      width: WIDTH,
      height: HEIGHT,
      view,
      y:
        yRange ??
        visibleYRange(
          xs,
          lines.map((l) => l.values),
          view,
          zeroLine,
        ),
      invert: gainLoss,
    }),
    [xs, lines, view, yRange, zeroLine, gainLoss],
  );
  const inView = (x: number) => x >= view[0] && x <= view[1];
  const zeroY = plotY(box, 0);
  const area = gainLoss && lines[0] ? areaPath(box, xs, lines[0].values) : "";
  const top = gainLoss ? box.y[0] : box.y[1];
  const bottom = gainLoss ? box.y[1] : box.y[0];

  return (
    <>
      <svg
        role="img"
        aria-label={`${title} against lap distance`}
        viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
        preserveAspectRatio="none"
      >
        {bands?.map((b, i) => (
          <rect
            key={i}
            x={plotX(box, b.from)}
            width={Math.max(0, plotX(box, b.to) - plotX(box, b.from))}
            y={0}
            height={HEIGHT}
            fill={b.color}
            opacity={0.16}
          />
        ))}
        {corners.filter((c) => inView(c.apexPct)).map((c) => (
          <line
            key={c.number}
            className="trace-corner"
            x1={plotX(box, c.apexPct)}
            x2={plotX(box, c.apexPct)}
            y1={0}
            y2={HEIGHT}
          />
        ))}
        {markers?.filter((m) => inView(m.at)).map((m, i) => (
          <line
            key={`m${i}`}
            className="trace-traffic"
            x1={plotX(box, m.at)}
            x2={plotX(box, m.at)}
            y1={0}
            y2={HEIGHT}
            stroke={m.color}
          />
        ))}
        {zeroLine ? (
          <line className="trace-zero" x1={0} x2={WIDTH} y1={zeroY} y2={zeroY} />
        ) : null}
        {area ? (
          <>
            <clipPath id={`${clipId}gain`}>
              <rect x={0} y={0} width={WIDTH} height={Math.max(0, zeroY)} />
            </clipPath>
            <clipPath id={`${clipId}loss`}>
              <rect x={0} y={zeroY} width={WIDTH} height={Math.max(0, HEIGHT - zeroY)} />
            </clipPath>
            <path d={area} className="trace-gain" clipPath={`url(#${clipId}gain)`} />
            <path d={area} className="trace-loss" clipPath={`url(#${clipId}loss)`} />
          </>
        ) : null}
        {/* Last line on top: draw in reverse so the first (A) wins. */}
        {[...lines].reverse().map((l) => (
          <path
            key={l.label}
            className="trace-line"
            d={linePath(box, xs, l.values, step)}
            stroke={l.color}
            strokeDasharray={l.dashed ? "6 4" : undefined}
          />
        ))}
      </svg>
      <span className="trace-y trace-y-top mono">{format(top)}</span>
      <span className="trace-y trace-y-bottom mono">{format(bottom)}</span>
    </>
  );
});
