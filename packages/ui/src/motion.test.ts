import { describe, expect, it } from "vitest";
import { cameraFlightMs, motion, motionDuration } from "./motion";

describe("motion timing contract", () => {
  it("bounds camera travel", () => {
    expect(cameraFlightMs(0, 390)).toBe(300);
    expect(cameraFlightMs(390, 390)).toBe(420);
    expect(cameraFlightMs(1e12, 0)).toBe(700);
  });
  it("sets every named duration to zero in reduced mode", () => {
    for (const name of Object.keys(motion.duration) as (keyof typeof motion.duration)[]) {
      expect(motionDuration(name, "reduced")).toBe(0);
      expect(motionDuration(name, "full")).toBeGreaterThan(0);
    }
  });
});
