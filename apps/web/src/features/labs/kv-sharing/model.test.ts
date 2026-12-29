import { expect, it } from "vitest";
import { cache } from "./model";

it("counts both tensors in all layers", () => {
  expect(cache("MHA", 32768).bytes).toBe(16 * 2 ** 30);
  expect(cache("GQA", 32768).bytes).toBe(4 * 2 ** 30);
  expect(cache("GQA", 32768, 4).fan).toBe(8);
  expect(cache("MQA", 32768).bytes).toBe(2 ** 29);
});
it("keeps the position key separate from the latent", () => {
  expect(cache("Latent", 1).perToken).toBe(36864);
  expect(cache("Latent", 32768).fits).toBe(true);
});
