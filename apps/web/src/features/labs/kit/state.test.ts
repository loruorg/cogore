import { expect, it } from "vitest";
import { between, decode, encode, type Field, fields } from "./state";

const labs = import.meta.glob<{ settings: Field<unknown> }>("../*/live.ts", { eager: true });
for (const [file, { settings }] of Object.entries(labs)) {
  const id = file.split("/")[1] ?? "";
  it(`round trips ${id} and ignores incomplete or foreign settings`, () => {
    const state = settings.example;
    const code = encode(id, state);
    expect(decode(id, settings, code)).toEqual(state);
    expect(decode(id, settings, code.replace("#v1:", "#v0:"))).toBeUndefined();
    expect(decode("other", settings, code)).toBeUndefined();
    expect(decode(id, settings, code.slice(0, -3))).toBeUndefined();
    expect(decode(id, settings, encode(id, []))).toBeUndefined();
    if (Array.isArray(state)) {
      for (const i of state.keys()) {
        expect(decode(id, settings, encode(id, state.with(i, {})))).toBeUndefined();
      }
    }
  });
}

it("rejects noncanonical, oversized and off-scale settings", () => {
  const schema = fields(between(1, 9, 2));
  for (const hash of [
    "#v1:bad!",
    "#v1:AA",
    `#v1:${"A".repeat(2048)}`,
    encode("a", [2]),
    encode("a", [11]),
    encode("a", [-1]),
  ]) {
    expect(decode("a", schema, hash)).toBeUndefined();
  }
});

it("keeps a typed sample and rejects an impossible merge", () => {
  const field = labs["../bpe-merges/live.ts"]?.settings;
  if (!field) throw new Error("Include the tokenizer lab.");
  const sample = ["café café", [0]];
  expect(decode("bpe-merges", field, encode("bpe-merges", sample))).toEqual(sample);
  expect(decode("bpe-merges", field, encode("bpe-merges", ["ab", [0]]))).toBeUndefined();
});
