import { afterEach, describe, expect, it, vi } from "vitest";
import { permitsSavedDaily, remainingSeconds } from "./data";

vi.mock("../../lib/api", () => ({ api: {}, result: (value: unknown) => value }));
afterEach(() => vi.useRealTimers());

describe("Daily UTC clock", () => {
  it("uses fresh server time and monotonic elapsed time despite a wrong device date", () => {
    vi.useFakeTimers();
    vi.setSystemTime("1999-01-01T00:00:00Z");
    const close = "2026-10-04T00:00:00Z";
    const server = "2026-10-03T23:59:58Z";
    expect(remainingSeconds(close, server, 100, 1_100)).toBe(1);
    vi.setSystemTime("2040-01-01T00:00:00Z");
    expect(remainingSeconds(close, server, 100, 1_100)).toBe(1);
    expect(remainingSeconds(close, server, 100, 2_100)).toBe(0);
    expect(remainingSeconds(close, server, 100, 90_000)).toBe(0);
  });
  it("has no countdown for saved metadata without a fresh server time", () => {
    expect(remainingSeconds("2026-10-04T00:00:00Z", "", 0, 0)).toBeNull();
    expect(remainingSeconds("invalid", "2026-10-03T12:00:00Z", 0, 0)).toBeNull();
  });
  it("opens the next UTC day at one second without using the old clock", () => {
    expect(remainingSeconds("2026-10-05T00:00:00Z", "2026-10-04T00:00:01Z", 500, 500)).toBe(86_399);
  });
});

describe("Daily saved data access", () => {
  it("allows a lost connection or timeout without relying on the device online flag", () => {
    expect(permitsSavedDaily(new TypeError("Failed to fetch"))).toBe(true);
    expect(permitsSavedDaily(new DOMException("Timed out", "TimeoutError"))).toBe(true);
    expect(permitsSavedDaily(new DOMException("Disconnected", "NetworkError"))).toBe(true);
  });
  it("does not replace a server denial, invalid response, or explicit abort with cached approval", () => {
    for (const status of [401, 403, 404, 503])
      expect(permitsSavedDaily(Object.assign(new Error("Denied"), { status }))).toBe(false);
    expect(permitsSavedDaily(new SyntaxError("Invalid JSON"))).toBe(false);
    expect(permitsSavedDaily(new DOMException("Cancelled", "AbortError"))).toBe(false);
  });
});
