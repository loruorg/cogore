import { expect, it } from "vitest";
import { areas, decoder, initial } from "./model";

it("counts tied embeddings once and both causal products", () => {
  const p = decoder(initial);
  expect(p.hidden).toBe(11008);
  expect(p.parts[1]?.params).toBe(524288000);
  expect(p.parts[2]?.params).toBe(1342177280);
  expect(p.flops - 6 * p.params).toBe(6 * 4096 * 4097 * 32);
  expect(decoder({ ...initial, length: 65536 }).passed).toBe(true);
});
it("allocates the full rectangle with proportional areas", () => {
  for (const key of ["params", "flops"] as const) {
    const model = decoder(initial);
    const map = areas(initial, key);
    expect(map.reduce((n, r) => n + r.width * r.height, 0)).toBeCloseTo(1);
    map.forEach((r, i) => {
      expect(r.width * r.height).toBeCloseTo((model.parts[i]?.[key] ?? 0) / model[key]);
    });
  }
});
