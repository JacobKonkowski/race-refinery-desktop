import { describe, expect, it } from "vitest";
import {
  areaPath,
  clampZoom,
  linePath,
  nearestIndex,
  visibleYRange,
  zoomToCorner,
  type PlotBox,
} from "./traceMath";

const box: PlotBox = { width: 100, height: 10, view: [0, 1], y: [0, 10] };

describe("zoom", () => {
  it("orders, clamps, and never collapses", () => {
    expect(clampZoom(0.6, 0.2)).toEqual([0.2, 0.6]);
    expect(clampZoom(-1, 2)).toEqual([0, 1]);
    const [lo, hi] = clampZoom(1, 1);
    expect(hi).toBeCloseTo(1);
    expect(hi - lo).toBeCloseTo(0.01);
  });

  it("pads a corner", () => {
    const [lo, hi] = zoomToCorner(0.2, 0.3);
    expect(lo).toBeCloseTo(0.19);
    expect(hi).toBeCloseTo(0.31);
  });
});

describe("nearestIndex", () => {
  it("picks the closest sample", () => {
    const xs = [0, 0.5, 1];
    expect(nearestIndex(xs, 0.2)).toBe(0);
    expect(nearestIndex(xs, 0.3)).toBe(1);
    expect(nearestIndex(xs, 2)).toBe(2);
    expect(nearestIndex([], 0)).toBe(-1);
  });
});

describe("visibleYRange", () => {
  it("only looks at samples in view", () => {
    const [lo, hi] = visibleYRange([0, 0.5, 1], [[0, 50, 1000]], [0, 0.6]);
    expect(lo).toBeCloseTo(-3);
    expect(hi).toBeCloseTo(53);
  });

  it("survives missing and flat data", () => {
    expect(visibleYRange([0, 1], [[null, null]], [0, 1])).toEqual([0, 1]);
    const [lo, hi] = visibleYRange([0, 1], [[5, 5]], [0, 1]);
    expect(hi).toBeGreaterThan(lo);
  });
});

describe("paths", () => {
  it("leaves a gap where the channel is missing", () => {
    expect(linePath(box, [0, 0.25, 0.5, 1], [0, null, 10, 0])).toBe(
      "M0.0,10.0M50.0,0.0L100.0,10.0",
    );
  });

  it("steps gear changes", () => {
    expect(linePath(box, [0, 1], [0, 10], true)).toBe("M0.0,10.0L100.0,10.0L100.0,0.0");
  });

  it("draws losses downward when inverted and closes to zero", () => {
    expect(areaPath({ ...box, invert: true }, [0, 1], [0, 10])).toBe(
      "M0.0,0.0L0.0,0.0L100.0,10.0L100.0,0.0Z",
    );
  });

  it("runs one sample past a zoomed edge", () => {
    const d = linePath({ ...box, view: [0.4, 0.6] }, [0, 0.3, 0.5, 0.7, 1], [1, 2, 3, 4, 5]);
    expect(d.match(/[ML]/g)).toHaveLength(3);
  });
});
