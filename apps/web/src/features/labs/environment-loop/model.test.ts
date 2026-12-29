import { expect, it } from "vitest";
import { agent, done, fixed, observe, reset, step } from "./model";

it("keeps both ledgers indistinguishable until inspection", () => {
  expect(observe(reset("A"))).toEqual(observe(reset("B")));
  for (const id of ["A", "B"] as const) {
    let world = reset(id);
    for (let i = 0; i < 3; i++) world = step(world, agent(observe(world)));
    expect(world.calls).toEqual(["Inspect", `Refund ${id}`, "Close"]);
    expect(fixed(world)).toBe(true);
    expect(step(world, "Inspect")).toBe(world);
  }
});
it("distinguishes closure, refund and timeout", () => {
  expect(fixed(step(reset(), "Close"))).toBe(false);
  const w = step(step(reset(), "Refund A"), "Refund B");
  expect(w.refunded).toBe("A");
  expect(fixed(step(w, "Close"))).toBe(false);
  expect(done(step(w, "Inspect"))).toBe(true);
});
