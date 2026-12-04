/** Geometry for the SVG trace charts. X is lap fraction, 0..1. */

export type Range = [number, number];

export const FULL_LAP: Range = [0, 1];
/** Narrowest zoom, as a lap fraction. */
export const MIN_ZOOM = 0.01;

/** Keep a zoom inside the lap, ordered, and wide enough to read. */
export function clampZoom(a: number, b: number): Range {
  let lo = Math.max(0, Math.min(a, b));
  let hi = Math.min(1, Math.max(a, b));
  if (hi - lo < MIN_ZOOM) {
    const mid = (lo + hi) / 2;
    lo = Math.max(0, Math.min(1 - MIN_ZOOM, mid - MIN_ZOOM / 2));
    hi = lo + MIN_ZOOM;
  }
  return [lo, hi];
}

/** A corner plus a little of the track either side. */
export function zoomToCorner(entry: number, exit: number): Range {
  const pad = Math.max(0.005, (exit - entry) * 0.1);
  return clampZoom(entry - pad, exit + pad);
}

/** Index of the sample closest to `x`; `xs` ascends. */
export function nearestIndex(xs: number[], x: number): number {
  if (xs.length === 0) return -1;
  let lo = 0;
  let hi = xs.length - 1;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (xs[mid] < x) lo = mid + 1;
    else hi = mid;
  }
  return lo > 0 && x - xs[lo - 1] <= xs[lo] - x ? lo - 1 : lo;
}

/** Y range over the visible samples, padded; a flat line still gets some height. */
export function visibleYRange(
  xs: number[],
  series: (number | null)[][],
  view: Range,
  includeZero = false,
): Range {
  let lo = includeZero ? 0 : Infinity;
  let hi = includeZero ? 0 : -Infinity;
  for (let i = 0; i < xs.length; i++) {
    if (xs[i] < view[0] || xs[i] > view[1]) continue;
    for (const s of series) {
      const v = s[i];
      if (v == null) continue;
      if (v < lo) lo = v;
      if (v > hi) hi = v;
    }
  }
  if (!Number.isFinite(lo) || !Number.isFinite(hi)) return [0, 1];
  const pad = (hi - lo) * 0.06 || Math.max(1, Math.abs(hi) * 0.06);
  return [lo - pad, hi + pad];
}

export interface PlotBox {
  width: number;
  height: number;
  view: Range;
  y: Range;
  /** Larger values lower on the chart. */
  invert?: boolean;
}

export function plotX(box: PlotBox, x: number): number {
  return ((x - box.view[0]) / (box.view[1] - box.view[0])) * box.width;
}

export function plotY(box: PlotBox, v: number): number {
  const t = (v - box.y[0]) / (box.y[1] - box.y[0]);
  return (box.invert ? t : 1 - t) * box.height;
}

/** Runs of consecutive samples, so gaps in a channel stay gaps. */
export function runs(xs: number[], values: (number | null)[], view: Range): number[][] {
  const out: number[][] = [];
  let current: number[] = [];
  for (let i = 0; i < xs.length; i++) {
    // Keep one sample beyond each edge so lines run to the border.
    const visible =
      (xs[i] >= view[0] || (i + 1 < xs.length && xs[i + 1] >= view[0])) &&
      (xs[i] <= view[1] || (i > 0 && xs[i - 1] <= view[1]));
    if (values[i] == null || !visible) {
      if (current.length > 0) out.push(current);
      current = [];
      continue;
    }
    current.push(i);
  }
  if (current.length > 0) out.push(current);
  return out;
}

export function linePath(
  box: PlotBox,
  xs: number[],
  values: (number | null)[],
  step = false,
): string {
  const parts: string[] = [];
  for (const run of runs(xs, values, box.view)) {
    let prevY = 0;
    run.forEach((i, n) => {
      const x = plotX(box, xs[i]).toFixed(1);
      const y = plotY(box, values[i]!);
      if (n === 0) parts.push(`M${x},${y.toFixed(1)}`);
      else if (step) parts.push(`L${x},${prevY.toFixed(1)}L${x},${y.toFixed(1)}`);
      else parts.push(`L${x},${y.toFixed(1)}`);
      prevY = y;
    });
  }
  return parts.join("");
}

/** The line closed down to zero, for shading gain and loss. */
export function areaPath(box: PlotBox, xs: number[], values: (number | null)[]): string {
  const zero = plotY(box, 0).toFixed(1);
  return runs(xs, values, box.view)
    .map((run) => {
      const line = run
        .map((i) => `L${plotX(box, xs[i]).toFixed(1)},${plotY(box, values[i]!).toFixed(1)}`)
        .join("");
      const first = plotX(box, xs[run[0]]).toFixed(1);
      const last = plotX(box, xs[run[run.length - 1]]).toFixed(1);
      return `M${first},${zero}${line}L${last},${zero}Z`;
    })
    .join("");
}
