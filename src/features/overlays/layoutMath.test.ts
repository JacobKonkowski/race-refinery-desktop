import { describe, expect, it } from "vitest";
import { editorBounds, moved, resized } from "./layoutMath";

const screen = { w: 1920, h: 1080 };
const bounds = { x: 0, y: 0, ...screen };
const rect = { x: 100, y: 100, w: 320, h: 200 };

describe("overlay layout", () => {
  it("snaps and stays on screen", () => {
    expect(moved(rect, 5, -3, bounds)).toEqual({ ...rect, x: 104, y: 96 });
    expect(moved(rect, 9999, -9999, bounds)).toEqual({ ...rect, x: 1600, y: 0 });
  });

  it("resizes between the minimum and the edge", () => {
    expect(resized(rect, -9999, -9999, bounds)).toEqual({ ...rect, w: 120, h: 80 });
    expect(resized(rect, 9999, 40, bounds)).toEqual({ ...rect, w: 1820, h: 240 });
  });

  it("shows widgets that sit on another monitor", () => {
    expect(editorBounds(screen, [{ ...rect, x: -500 }])).toEqual({
      x: -500,
      y: 0,
      w: 2420,
      h: 1080,
    });
    expect(editorBounds(screen, [])).toEqual(bounds);
  });
});
