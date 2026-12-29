import { expect, it } from "vitest";
import { roof } from "./model";

it("counts both input and output traffic", () => {
  expect(roof(1, "projection").ops).toBe(33554432);
  expect(roof(1, "projection").bytes).toBe(33570816);
  expect(roof(128, "attention").intensity).toBeCloseTo(124.1212);
});
it("saturates the roof at different batch sizes", () => {
  expect(roof(161, "projection").compute).toBe(false);
  expect(roof(162, "projection").rate).toBe(300);
  expect(roof(155, "attention").compute).toBe(false);
  expect(roof(156, "attention").compute).toBe(true);
});
