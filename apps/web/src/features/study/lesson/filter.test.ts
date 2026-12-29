import { expect, it } from "vitest";
import { matches } from "./filter";

it("finds lessons by the start of each word, in any order", () => {
  const text = "Attention masks Causal, padding and document masks, with KV cache-size tests.";
  expect(matches(text, "mask att")).toBe(true);
  expect(matches(text, "kv cache")).toBe(true);
  expect(matches(text, "  ")).toBe(true);
  expect(matches(text, "asks")).toBe(false);
  expect(matches(text, "attention rotary")).toBe(false);
});
