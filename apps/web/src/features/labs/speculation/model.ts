export const initial = { length: 3, rate: 85, draftMs: 2 };
export const targetMs = 20;
export const maxDraft = 10;
/** Constant conditional acceptance. Verification produces a correction or one extra token. */
export function verify({ length, rate, draftMs }: typeof initial) {
  const survival = Array.from({ length }, (_, i) => (rate / 100) ** (i + 1));
  const accepted = survival.reduce((sum, p) => sum + p, 0);
  const tokens = 1 + accepted;
  const cost = length * draftMs + targetMs + length * 0.5;
  return { survival, tokens, cost, waste: length - accepted, speed: (targetMs * tokens) / cost };
}
export function best(state: typeof initial) {
  let length = 1;
  for (let i = 2; i <= maxDraft; i++)
    if (verify({ ...state, length: i }).speed > verify({ ...state, length }).speed) length = i;
  return length;
}
