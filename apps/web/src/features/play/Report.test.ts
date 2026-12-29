import { describe, expect, it } from "vitest";
import { translator } from "../../lib/i18n";
import { hostLimit } from "./host-limits";
import { metricValue, targetText } from "./Report";

describe("report units", () => {
  it("puts a unit after every number", () => {
    expect(metricValue("rto", 0.334384)).toBe("0.33 s");
    expect(targetText({ metric: "rto", class: null, min: null, max: 0.6 })).toBe("under 0.6 s");
    expect(metricValue("p99", 84.25)).toBe("84 ms");
    expect(metricValue("p99", 10_112)).toBe("10.1 s");
    expect(metricValue("p99", 4.25)).toBe("4.3 ms");
    expect(metricValue("errorRate", 0.001)).toBe("0.1%");
    expect(metricValue("availability", 0.9995)).toBe("99.95%");
    expect(metricValue("cost", 16)).toBe("16 USD/mo");
    expect(targetText({ metric: "lostWrites", class: null, min: null, max: 0 })).toBe("none");
    expect(targetText({ metric: "hitRatio", class: null, min: 0.9, max: null })).toBe(
      "at least 90%",
    );
  });
});

describe("host limits", () => {
  it("gives each value the host unit and tells the player how to fix the board", () => {
    const t = translator();
    const cpu = hostLimit({ textKey: "sim.limit.hostCpu", measured: 4, maximum: 2 }, t);
    expect(cpu).toMatchObject({ value: "4 vCPU", goal: "at most 2 vCPU" });
    expect(cpu?.explanation).toContain("Move a part");
    expect(hostLimit({ textKey: "sim.limit.hostRam", measured: 12, maximum: 8 }, t)?.value).toBe(
      "12 GB",
    );
    expect(hostLimit({ textKey: "sim.limit.budget", measured: 12, maximum: 8 }, t)).toBeNull();
  });
});
