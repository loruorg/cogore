import { describe, expect, it } from "vitest";
import { canonicalJsonInteger } from "./path-number-token.js";

describe("exact JSON integer tokens", () => {
  it("accepts integral decimal and scientific forms at the safe boundary", () => {
    for (const [token, expected] of [
      ["0", "0"],
      ["1", "1"],
      ["-42", "-42"],
      ["1.0", "1"],
      ["1.20e1", "12"],
      ["12.345e3", "12345"],
      ["12000e-3", "12"],
      ["0.0000100e+5", "1"],
      ["1E+00015", "1000000000000000"],
      ["9007199254740991.0", "9007199254740991"],
      ["900719925474099100e-2", "9007199254740991"],
      ["90071992547409910e-1", "9007199254740991"],
      ["-9.007199254740991e15", "-9007199254740991"],
    ] as const)
      expect(canonicalJsonInteger(token), token).toBe(expected);
  });

  it("retains negative zero even with a huge exponent", () => {
    for (const token of ["0", "0.0", "0e999999", "0e-999999", "0.000e+000000", "0E-0"]) {
      expect(canonicalJsonInteger(token)).toBe("0");
      expect(canonicalJsonInteger(`-${token}`)).toBe("-0");
    }
  });

  it("rejects fractions that floating point would round or underflow", () => {
    for (const token of [
      "1000000000000000.1",
      "1e-999",
      "1.00000000000000001",
      "9007199254740990.9",
      "-1e-999999",
      "1.2",
      "12000e-4",
      "0.0001",
    ])
      expect(() => canonicalJsonInteger(token), token).toThrow();
  });

  it("rejects unsafe magnitudes on both sides", () => {
    for (const token of [
      "9007199254740992",
      "9007199254740992.0",
      "1e16",
      "1e999999",
      "100000000000000000000",
    ]) {
      expect(() => canonicalJsonInteger(token), token).toThrow();
      expect(() => canonicalJsonInteger(`-${token}`), `-${token}`).toThrow();
    }
  });

  it("requires a complete JSON number token", () => {
    for (const token of [
      "",
      "-",
      "+1",
      "01",
      "-01",
      ".1",
      "1.",
      "1e",
      "1e+",
      "1e-",
      "--1",
      "1ee1",
      "1e1.0",
      "1_000",
      " 1",
      "1\n",
      "NaN",
      "Infinity",
      "0x10",
      "1,",
      "１",
      "1\0",
      "0e999999x",
      "0.0.0",
      "0e+-1",
    ])
      expect(() => canonicalJsonInteger(token), token).toThrow(SyntaxError);
  });

  it("cancels long coefficients and exponents without a large numeric allocation", () => {
    const zeros = "0".repeat(100_000);
    expect(canonicalJsonInteger(`1${zeros}e-100000`)).toBe("1");
    expect(canonicalJsonInteger(`0.${zeros}1e100001`)).toBe("1");
    expect(canonicalJsonInteger(`9007199254740991${zeros}e-100000`)).toBe("9007199254740991");
    expect(() => canonicalJsonInteger(`1${zeros}1e-100001`)).toThrow();
    expect(canonicalJsonInteger(`-0e${zeros}999999`)).toBe("-0");
    expect(() => canonicalJsonInteger(`1e${zeros}999999`)).toThrow();
  });

  it("matches an independent bounded integer oracle across shifts and signs", () => {
    for (let coefficient = -128; coefficient <= 128; coefficient++) {
      for (let exponent = -3; exponent <= 8; exponent++) {
        const token = `${coefficient < 0 ? "-" : ""}0.${Math.abs(coefficient).toString().padStart(4, "0")}e${exponent}`;
        const shift = exponent - 4;
        const value = BigInt(coefficient);
        if (shift >= 0) {
          expect(canonicalJsonInteger(token), token).toBe(
            (value * 10n ** BigInt(shift)).toString(),
          );
        } else {
          const divisor = 10n ** BigInt(-shift);
          if (value % divisor === 0n)
            expect(canonicalJsonInteger(token), token).toBe((value / divisor).toString());
          else expect(() => canonicalJsonInteger(token), token).toThrow();
        }
      }
    }
  });
});
