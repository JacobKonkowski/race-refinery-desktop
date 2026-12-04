import type { WidgetPlacement } from "../../shared/types";

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Smallest window the overlay host will open. */
export const MIN_W = 120;
export const MIN_H = 80;
const GRID = 4;

const snap = (v: number) => Math.round(v / GRID) * GRID;

export function rectOf(p: WidgetPlacement): Rect {
  return {
    x: p.desktopX,
    y: p.desktopY,
    w: Math.max(MIN_W, p.desktopW),
    h: Math.max(MIN_H, p.desktopH),
  };
}

/** The main screen plus any widget placed outside it (a second monitor). */
export function editorBounds(screen: { w: number; h: number }, rects: Rect[]): Rect {
  const x0 = Math.min(0, ...rects.map((r) => r.x));
  const y0 = Math.min(0, ...rects.map((r) => r.y));
  const x1 = Math.max(screen.w, ...rects.map((r) => r.x + r.w));
  const y1 = Math.max(screen.h, ...rects.map((r) => r.y + r.h));
  return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
}

/** Move, snapped to the grid and kept inside `bounds`. */
export function moved(r: Rect, dx: number, dy: number, bounds: Rect): Rect {
  const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(Math.max(lo, hi), v));
  return {
    ...r,
    x: clamp(snap(r.x + dx), bounds.x, bounds.x + bounds.w - r.w),
    y: clamp(snap(r.y + dy), bounds.y, bounds.y + bounds.h - r.h),
  };
}

/** Resize from the bottom-right corner, kept inside `bounds`. */
export function resized(r: Rect, dw: number, dh: number, bounds: Rect): Rect {
  return {
    ...r,
    w: Math.max(MIN_W, Math.min(snap(r.w + dw), bounds.x + bounds.w - r.x)),
    h: Math.max(MIN_H, Math.min(snap(r.h + dh), bounds.y + bounds.h - r.y)),
  };
}

export function toPlacement(r: Rect): Partial<WidgetPlacement> {
  return { desktopX: r.x, desktopY: r.y, desktopW: r.w, desktopH: r.h };
}
