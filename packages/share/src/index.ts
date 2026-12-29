export * from "./text";

export interface ShareResult {
  kind: "daily" | "level" | "challenge" | "profile";
  title: string;
  locale: string;
  theme: string;
  pass: boolean;
  stars: 0 | 1 | 2 | 3;
  p99Ms: number;
  costUsdMonth: number;
  parts: number;
  dailyNumber?: number;
  percentile?: number;
  url: string;
}

export interface ShareLayout {
  version: 1;
  id: "og" | "square";
  width: number;
  height: number;
  defaultTheme: "oxblood";
  background: "mask";
  panel: {
    x: number;
    y: number;
    width: number;
    height: number;
    chamfer: number;
    fill: "mask-raised";
    mouseBites: { radius: number; gap: number; edge: "top-bottom" };
  };
  board: { x: number; y: number; width: number; height: number; zoom: "L1" };
  text: Record<
    "title" | "result" | "revision" | "wordmark" | "url",
    {
      x: number;
      y: number;
      maxWidth: number;
      font: "trace" | "system" | "geist";
      size: number;
      weight: number;
      tracking: number;
      fill: "silk" | "silk-muted" | "pad";
      maxLines: number;
    }
  >;
}

/** Both the browser preview and server renderer use the same layout JSON. */
export const SHARE_SIZES = {
  og: { width: 1200, height: 630 },
  square: { width: 1080, height: 1080 },
} as const;
export * from "./preview";
