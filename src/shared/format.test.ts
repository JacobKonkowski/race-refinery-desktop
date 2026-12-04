import { describe, expect, it } from "vitest";
import { formatDelta, formatLapTime, formatSpeedKph } from "./format";

describe("formatLapTime", () => {
  it("formats under a minute", () => {
    expect(formatLapTime(23_456)).toBe("23.456");
  });
  it("formats minutes", () => {
    expect(formatLapTime(83_456)).toBe("1:23.456");
  });
  it("rolls rounded seconds over into minutes", () => {
    expect(formatLapTime(59_999.6)).toBe("1:00.000");
    expect(formatLapTime(119_999.6)).toBe("2:00.000");
    expect(formatLapTime(119_999.4)).toBe("1:59.999");
  });
  it("handles empty", () => {
    expect(formatLapTime(null)).toBe("—");
  });
});

describe("formatDelta", () => {
  it("signs positive", () => {
    expect(formatDelta(184)).toBe("+0.184");
  });
});

describe("formatSpeedKph", () => {
  it("converts from m/s", () => {
    expect(formatSpeedKph(55.56)).toBe("200");
  });
});
