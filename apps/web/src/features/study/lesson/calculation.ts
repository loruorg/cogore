import { evaluate } from "@cogore/study";

const superscript = (digits: string) =>
  digits
    .replaceAll("+", "")
    .replace(/[-0-9]/gu, (d) => (d === "-" ? "⁻" : "⁰¹²³⁴⁵⁶⁷⁸⁹".charAt(Number(d))));

function readable(value: string, expression = false) {
  return value
    .replaceAll("_", "")
    .replace(/(\d+(?:\.\d+)?)e([-+]?\d+)/giu, (_, n: string, exponent: string) => {
      const product = `${n === "1" ? "" : `${n} × `}10${superscript(exponent)}`;
      return expression ? `(${product})` : product;
    })
    .replace(/\s*\^\s*(-?\d+)\b(?![.]|\s*\^)/gu, (_, n: string) => superscript(n))
    .replace(/\s*\*\s*/gu, " × ")
    .replace(/\s*\/\s*/gu, " ÷ ")
    .replace(/(?<![.\d])\d{5,}/gu, (n) => n.replace(/\B(?=(?:\d{3})+$)/gu, ","))
    .replaceAll("-", "−")
    .replace(/\bpi\b/gu, "π")
    .replace(/\bsqrt\(/gu, "√(")
    .replace(/\blog(2|10)\(/gu, (_, base: string) => (base === "2" ? "log₂(" : "log₁₀("));
}

/** Run the course check at build time. Keep its precision separate from the accepted answer. */
export function calculation(check: string, unit = ""): string {
  const value = evaluate(check);
  const rounded = Number.isSafeInteger(value) ? value : Number(value.toPrecision(10));
  const expression = readable(check.replace(/\s+/gu, " ").trim(), true);
  return `${expression} ${rounded === value ? "=" : "≈"} ${readable(String(rounded))} ${unit}`.trim();
}
