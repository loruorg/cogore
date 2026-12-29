export const worldTokens = [
  "mask",
  "mask-raised",
  "mask-sunken",
  "silk",
  "silk-muted",
  "copper",
  "copper-hot",
  "pad",
  "chip",
  "chip-ink",
  "signal",
  "ok",
  "warn",
  "hot",
  "fail",
] as const;
export type WorldToken = (typeof worldTokens)[number];
export interface Theme {
  id: string;
  name: string;
  appearance: "light" | "dark";
  colors: Record<WorldToken, string>;
  primary: string;
  primaryForeground: string;
  primaryHover: string;
  primaryPress: string;
  accentForeground: string;
  failInk: string;
  /** Gold for what the learner earned: fill, text on the page, text on the fill. */
  reward: string;
  rewardInk: string;
  onReward: string;
  link: string;
  grainOpacity: number;
  weaveOpacity: number;
}
