import { expect, it, vi } from "vitest";
import { createHaptics } from "./haptics";

it("permits one player pattern per 250 ms and rejects passive events", () => {
  let now = 0;
  const vibrate = vi.fn(() => true);
  const haptics = createHaptics({ now: () => now, vibrate });
  expect(haptics.play("failure", "simulation")).toBe(false);
  expect(haptics.play("land", "player")).toBe(true);
  now = 249;
  expect(haptics.play("pass", "player")).toBe(false);
  now = 250;
  expect(haptics.play("pass", "player")).toBe(true);
  expect(vibrate.mock.calls).toEqual([[[10]], [[8, 30, 8, 30, 16]]]);
  haptics.setEnabled(false);
  now = 500;
  expect(haptics.play("cut", "player")).toBe(false);
  haptics.setEnabled(true);
  expect(haptics.play("cut", "player")).toBe(true);
});

it("does not reserve the next time slot when the device refuses vibration", () => {
  const vibrate = vi.fn().mockReturnValueOnce(false).mockReturnValue(true);
  const haptics = createHaptics({ now: () => 0, vibrate });
  expect(haptics.play("land", "player")).toBe(false);
  expect(haptics.play("connect", "player")).toBe(true);
});
