import type { MedalId } from "@cogore/study/game";

/** One solid coin per medal: a face, a lower edge, and a cut-out that says what it is for. */
const glyphs = {
  light:
    "M20 9v4M20 27v4M9 20h4M27 20h4M12.2 12.2l2.9 2.9M24.9 24.9l2.9 2.9M12.2 27.8l2.9-2.9M24.9 15.1l2.9-2.9M20 16.6a3.4 3.4 0 1 0 0 6.8 3.4 3.4 0 0 0 0-6.8z",
  days: "M11 26h18M11 20h18M11 14h18",
  right: "M12 20.5l5.5 5.5L28.5 14.5",
  combo: "M12 15l5 5-5 5M18 15l5 5-5 5M24 15l5 5-5 5",
  perfect: "M20 11l8 9-8 9-8-9z",
  review: "M27.5 17.5A8 8 0 1 0 28 20M28 12.5v5.5h-5.5",
  lab: "M11 15h18M11 25h18M16 12v6M24 22v6",
  level: "M14 14h12v12H14zM10.5 17.5H14M10.5 22.5H14M26 17.5h3.500M26 22.5h3.5",
  gate: "M12 28V18a8 8 0 0 1 16 0v10M20 28v-8",
  flag: "M14 29V11h13l-3.500 5 3.500 5H14",
} as const;
const family: Record<MedalId, keyof typeof glyphs> = {
  "first-light": "light",
  "lessons-25": "light",
  "lessons-100": "light",
  "streak-3": "days",
  "streak-7": "days",
  "streak-30": "days",
  "streak-100": "days",
  "right-100": "right",
  "right-1000": "right",
  "combo-10": "combo",
  "combo-25": "combo",
  "perfect-1": "perfect",
  "perfect-20": "perfect",
  "reviews-500": "review",
  "labs-20": "lab",
  "levels-10": "level",
  "module-1": "gate",
  "path-1": "flag",
};
export const medalGlyph = (id: MedalId) => glyphs[family[id]];
