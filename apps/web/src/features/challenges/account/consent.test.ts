import { beforeEach, describe, expect, it, vi } from "vitest";
import { newProgress } from "../progress";
import { hasGuestChallengeProgress, setGuestChallengeChoiceLocked } from "./consent";
import { scope } from "./fixtures.test-support";

const calls = vi.hoisted(() => ({ guest: vi.fn(), setConsent: vi.fn(), held: vi.fn() }));
vi.mock("./store", () => ({ accountStore: { guest: calls.guest, setConsent: calls.setConsent } }));
vi.mock("../../../state/signin-completion", () => ({ completionIsHeld: calls.held }));
beforeEach(() => {
  vi.clearAllMocks();
  calls.held.mockResolvedValue(true);
});

describe("existing guest challenge choice", () => {
  it("includes a new attempt before its first passed stage", async () => {
    const guest = newProgress(scope.identity);
    calls.guest.mockResolvedValue(guest);
    expect(await hasGuestChallengeProgress(scope.identity)).toBe(true);
    expect(calls.guest).toHaveBeenCalledWith(scope.identity);
  });
  it("conservatively asks the existing choice for a malformed record", async () => {
    calls.guest.mockResolvedValue({ attemptId: "bad" });
    expect(await hasGuestChallengeProgress(scope.identity)).toBe(true);
    await setGuestChallengeChoiceLocked(scope.ownerId, true, scope.identity);
    expect(calls.setConsent).not.toHaveBeenCalled();
  });
  it("does not add challenge consent when no current guest attempt exists", async () => {
    calls.guest.mockResolvedValue(null);
    expect(await hasGuestChallengeProgress(scope.identity)).toBe(false);
    await setGuestChallengeChoiceLocked(scope.ownerId, true, scope.identity);
    expect(calls.setConsent).not.toHaveBeenCalled();
  });
  it("stores each answer against the exact account and attempt", async () => {
    const guest = newProgress(scope.identity);
    calls.guest.mockResolvedValue(guest);
    for (const allowed of [false, true]) {
      await setGuestChallengeChoiceLocked(scope.ownerId, allowed, scope.identity);
      expect(calls.setConsent).toHaveBeenLastCalledWith({
        ownerId: scope.ownerId,
        attemptId: guest.attemptId,
        allowed,
      });
    }
  });
  it("requires the durable completion hold before recording a choice", async () => {
    calls.held.mockResolvedValue(false);
    await expect(
      setGuestChallengeChoiceLocked(scope.ownerId, true, scope.identity),
    ).rejects.toThrow("challenge.unavailable");
    expect(calls.guest).not.toHaveBeenCalled();
    expect(calls.setConsent).not.toHaveBeenCalled();
  });
});
