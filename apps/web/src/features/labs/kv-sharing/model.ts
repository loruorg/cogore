export const modes = ["MHA", "GQA", "MQA", "Latent"] as const;
export type Mode = (typeof modes)[number];
export const heads = 32,
  layers = 32,
  width = 128;
export const budget = 3 * 2 ** 30;
export function cache(mode: Mode, tokens: number, group = 8) {
  const banks = mode === "MHA" ? heads : mode === "GQA" ? group : 1;
  const perLayer = mode === "Latent" ? 512 + 64 : 2 * banks * width;
  const perToken = perLayer * layers * 2;
  const bytes = perToken * tokens;
  return {
    banks,
    fan: heads / banks,
    perToken,
    bytes,
    limit: Math.floor(budget / perToken),
    fits: bytes <= budget && tokens >= 32768,
  };
}
