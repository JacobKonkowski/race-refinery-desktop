import { describe, expect, it } from "vitest";
import { describeCorner, type CornerEvidence } from "./cornerText";

const base: CornerEvidence = {
  deltaMs: 310,
  cause: null,
  brakeM: -12.4,
  throttleM: 15,
  coastMs: 320,
  minSpeed: -1.4,
};

describe("describeCorner", () => {
  it("names the cause with its size", () => {
    expect(describeCorner({ ...base, cause: "earlyBrake" })).toBe(
      "Braked 12 m earlier, 5 km/h slower at the apex",
    );
    expect(describeCorner({ ...base, cause: "lateThrottle" })).toBe(
      "Full throttle 15 m later, 5 km/h slower at the apex",
    );
    expect(describeCorner({ ...base, cause: "coasting" })).toBe(
      "Coasted 0.3 s longer, 5 km/h slower at the apex",
    );
    expect(describeCorner({ ...base, cause: "lateBrake", brakeM: 8 })).toBe(
      "Braked 8 m later, then 5 km/h slower at the apex",
    );
  });

  it("leaves out an apex speed that was not slower", () => {
    expect(describeCorner({ ...base, cause: "earlyBrake", minSpeed: 1.4 })).toBe(
      "Braked 12 m earlier",
    );
  });

  it("does not invent a cause", () => {
    expect(describeCorner(base)).toBe("No single clear cause");
    expect(describeCorner({ ...base, deltaMs: 5 })).toBe("About level");
    expect(describeCorner({ ...base, deltaMs: -90, minSpeed: 2 })).toBe(
      "Gained time, 7 km/h faster at the apex",
    );
    expect(describeCorner({ ...base, deltaMs: -90 })).toBe("Gained time here");
  });
});
