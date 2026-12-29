const MAX_INTEGER = "9007199254740991";

/** Check decimal digits before a JSON decoder can round or underflow them. */
export function canonicalJsonInteger(token: string): string {
  const invalid = () => new SyntaxError("Invalid JSON number token.");
  const isDigit = (at: number) => {
    const code = token.charCodeAt(at);
    return code >= 48 && code <= 57;
  };
  const negative = token[0] === "-";
  let at = negative ? 1 : 0;
  const integerStart = at;
  if (token[at] === "0") at++;
  else if (isDigit(at) && token[at] !== "0") {
    while (isDigit(at)) at++;
  } else throw invalid();
  const integerEnd = at;
  let fractionStart = at;
  if (token[at] === ".") {
    fractionStart = ++at;
    while (isDigit(at)) at++;
    if (at === fractionStart) throw invalid();
  }
  const fractionEnd = at;
  let exponent = 0;
  let exponentNegative = false;
  if (token[at] === "e" || token[at] === "E") {
    at++;
    exponentNegative = token[at] === "-";
    if (token[at] === "+" || token[at] === "-") at++;
    const exponentStart = at;
    // A larger exponent cannot cancel this token's mantissa into a safe integer.
    // String lengths and this capped arithmetic are exact integers in JavaScript.
    const cap = token.length + 17;
    while (isDigit(at)) {
      exponent = Math.min(cap, exponent * 10 + token.charCodeAt(at) - 48);
      at++;
    }
    if (at === exponentStart) throw invalid();
  }
  if (at !== token.length) throw invalid();

  let head = "";
  let significantSpan = 0;
  let trailingZeros = 0;
  // Two passes over bounded spans avoid copying a long coefficient string.
  for (const [start, end] of [
    [integerStart, integerEnd],
    [fractionStart, fractionEnd],
  ] as const) {
    for (let index = start; index < end; index++) {
      const digit = token.charAt(index);
      if (digit === "0" && significantSpan === 0) continue;
      if (head.length < 16) head += digit;
      significantSpan++;
      trailingZeros = digit === "0" ? trailingZeros + 1 : 0;
    }
  }
  if (significantSpan === 0) return negative ? "-0" : "0";

  const coefficientDigits = significantSpan - trailingZeros;
  const shift =
    trailingZeros - (fractionEnd - fractionStart) + (exponentNegative ? -exponent : exponent);
  if (shift < 0) throw new RangeError("JSON number must be an exact integer.");
  if (coefficientDigits > 16 || shift > 16 || coefficientDigits + shift > 16)
    throw new RangeError("JSON integer exceeds the safe range.");
  const magnitude = head.slice(0, coefficientDigits) + "0".repeat(shift);
  if (magnitude.length === MAX_INTEGER.length && magnitude > MAX_INTEGER)
    throw new RangeError("JSON integer exceeds the safe range.");
  return negative ? `-${magnitude}` : magnitude;
}
