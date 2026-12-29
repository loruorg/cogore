import { expect, it } from "vitest";
import { calculation } from "./calculation";

it("shows the checked value, the unit and the order of operations", () => {
  expect(calculation("1_024 * (2^3 - 2) / 8", "bytes")).toBe("1024 × (2³ − 2) ÷ 8 = 768 bytes");
  expect(calculation("50000/250 * 6")).toBe("50,000 ÷ 250 × 6 = 1200");
  expect(calculation("log2(16) + sqrt(9)")).toBe("log₂(16) + √(9) = 7");
  expect(calculation("2 / 2.5e9")).toBe("2 ÷ (2.5 × 10⁹) = 8 × 10⁻¹⁰");
  expect(calculation("1 / 3", "s")).toBe("1 ÷ 3 ≈ 0.3333333333 s");
  expect(calculation("2^0.5")).toBe("2^0.5 ≈ 1.414213562");
});
