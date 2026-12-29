import { afterEach, beforeEach, expect, it, vi } from "vitest";

const state = vi.hoisted(() => ({ count: vi.fn(), has: vi.fn(), choice: vi.fn() }));
vi.mock("./local", () => ({ localDB: async () => ({ count: state.count }) }));
vi.mock("../features/challenges/account/consent", () => ({
  hasGuestChallengeProgress: state.has,
  setGuestChallengeChoiceLocked: state.choice,
}));

import {
  currentChallengeIdentity,
  hasGuestProgressToChoose,
  recordChallengeChoiceLocked,
} from "./challenge-identity";

const identity = { challengeId: "work-queue", contentVersion: "current-pack", simVersion: "sim-1" };
function page(value: unknown) {
  vi.stubGlobal("document", {
    querySelector: () => (value === null ? null : { content: JSON.stringify(value) }),
  });
}
beforeEach(() => {
  vi.clearAllMocks();
  state.count.mockResolvedValue(0);
  state.has.mockResolvedValue(true);
  page(identity);
});
afterEach(() => vi.unstubAllGlobals());

it("challenge-only guest work uses the exact page versions for the existing choice", async () => {
  expect(await hasGuestProgressToChoose()).toBe(true);
  expect(state.has).toHaveBeenCalledExactlyOnceWith(identity);
  expect(state.choice).not.toHaveBeenCalled();
});
it("a page without this challenge does not import any historical guest attempt", async () => {
  page(null);
  expect(currentChallengeIdentity()).toBeNull();
  expect(await hasGuestProgressToChoose()).toBe(false);
  await recordChallengeChoiceLocked("owner", true);
  expect(state.has).not.toHaveBeenCalled();
  expect(state.choice).not.toHaveBeenCalled();
});
it("campaign work still shows the same single choice", async () => {
  state.count.mockResolvedValue(1);
  expect(await hasGuestProgressToChoose()).toBe(true);
  expect(state.has).not.toHaveBeenCalled();
});
it("both choices retain the owner and exact loaded identity", async () => {
  await recordChallengeChoiceLocked("first-owner", false);
  await recordChallengeChoiceLocked("second-owner", true);
  expect(state.choice.mock.calls).toEqual([
    ["first-owner", false, identity],
    ["second-owner", true, identity],
  ]);
});
it("invalid page metadata and failed consent writes fail instead of silently completing", async () => {
  page({ ...identity, contentVersion: "" });
  expect(() => currentChallengeIdentity()).toThrow("challenge.invalidProgress");
  page(identity);
  state.choice.mockRejectedValueOnce(new Error("storage unavailable"));
  await expect(recordChallengeChoiceLocked("owner", true)).rejects.toThrow("storage unavailable");
});
