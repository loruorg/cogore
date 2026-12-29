/**
 * The value of a `check` expression. The linter uses it to prove each numeric answer.
 * Numbers (1.5e9, 1_000), + - * / ^, parentheses, `pi`, `e` and the functions below.
 */
const functions: Record<string, (...values: number[]) => number> = {
  sqrt: Math.sqrt,
  ln: Math.log,
  log2: Math.log2,
  log10: Math.log10,
  exp: Math.exp,
  min: Math.min,
  max: Math.max,
  ceil: Math.ceil,
  floor: Math.floor,
  round: Math.round,
  abs: Math.abs,
};
const constants: Record<string, number> = { pi: Math.PI, e: Math.E };

export function evaluate(source: string): number {
  const tokens =
    source.match(/\d[\d_]*(?:\.\d+)?(?:e[+-]?\d+)?|[a-z][a-z0-9]*|[-+*/^(),]|\S/giu) ?? [];
  let index = 0;
  const peek = () => tokens[index];
  const take = (expected?: string) => {
    const token = tokens[index++];
    if (token === undefined || (expected && token !== expected))
      throw new SyntaxError(`Expected ${expected ?? "a value"} in "${source}".`);
    return token;
  };
  const sum = (): number => {
    let value = product();
    while (peek() === "+" || peek() === "-") value += take() === "+" ? product() : -product();
    return value;
  };
  const product = (): number => {
    let value = unary();
    while (peek() === "*" || peek() === "/") {
      if (take() === "*") value *= unary();
      else value /= unary();
    }
    return value;
  };
  const unary = (): number => {
    if (peek() !== "-") return power();
    take();
    return -unary();
  };
  const power = (): number => {
    const base = atom();
    if (peek() !== "^") return base;
    take();
    return base ** unary();
  };
  const atom = (): number => {
    const token = take();
    if (token === "(") {
      const value = sum();
      take(")");
      return value;
    }
    if (/^\d/u.test(token)) return Number(token.replaceAll("_", ""));
    const call = functions[token];
    if (call) {
      take("(");
      const values = [sum()];
      while (peek() === ",") {
        take();
        values.push(sum());
      }
      take(")");
      return call(...values);
    }
    const constant = constants[token];
    if (constant === undefined) throw new SyntaxError(`Unknown name ${token} in "${source}".`);
    return constant;
  };
  const value = sum();
  if (index < tokens.length) throw new SyntaxError(`Unexpected ${tokens[index]} in "${source}".`);
  return value;
}
