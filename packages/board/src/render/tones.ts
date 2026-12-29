import { boardColor } from "./color";
import type { BoardColors } from "./scene";

/**
 * Colors that the board mixes from theme tokens. A resolved theme (hex or rgb) gives resolved
 * colors for the GPU. A token theme (`var(--x)`) gives CSS, so a static picture follows the
 * page theme before JavaScript runs.
 */
export interface BoardTones {
  /** Part outline: a dark line by Day, a gray hairline by Night. */
  edge: string;
  /** Zone fill and outline. */
  zone: string;
  zoneEdge: string;
  /** The empty load bar. */
  track: string;
  /** The load bar fill below the warning band. */
  meter: string;
  /** A soft drop shadow. */
  shadow: string;
  /** Link label pill fill and outline. */
  pill: string;
  pillEdge: string;
  /** A glyph on a part. */
  glyph: string;
  /** Faint dots on the board ground. */
  grid: string;
}

const cache = new WeakMap<BoardColors, BoardTones>();
const resolved = (css: string) => /^(#|rgb)/i.test(css.trim());

function mix(a: string, b: string, t: number): string {
  if (resolved(a) && resolved(b)) {
    const x = boardColor(a),
      y = boardColor(b);
    const channel = (i: number) =>
      Math.round(((x[i] ?? 0) * (1 - t) + (y[i] ?? 0) * t) * 255)
        .toString(16)
        .padStart(2, "0");
    return `#${channel(0)}${channel(1)}${channel(2)}`;
  }
  return `color-mix(in srgb, ${b} ${Math.round(t * 1000) / 10}%, ${a})`;
}

function light(css: string): boolean | undefined {
  if (!resolved(css)) return undefined;
  const [r = 0, g = 0, b = 0] = boardColor(css);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.5;
}

/** One value by Day and another by Night. Token themes defer the choice to CSS. */
function pick(mask: string, day: string, night: string): string {
  const isLight = light(mask);
  if (isLight === undefined) return `light-dark(${day}, ${night})`;
  return isLight ? day : night;
}

export function boardTones(colors: BoardColors): BoardTones {
  let found = cache.get(colors);
  if (found) return found;
  const { mask, maskRaised, chip, chipInk, silk } = colors;
  found = {
    edge: pick(mask, mix(chip, chipInk, 0.82), mix(chip, chipInk, 0.24)),
    zone: pick(mask, maskRaised, mix(mask, silk, 0.025)),
    zoneEdge: pick(mask, mix(mask, silk, 0.2), mix(mask, silk, 0.17)),
    track: pick(mask, mix(chip, chipInk, 0.09), mix(chip, chipInk, 0.12)),
    meter: pick(mask, mix(chip, chipInk, 0.72), mix(chip, chipInk, 0.78)),
    shadow: pick(mask, "rgb(0 0 0 / 0.14)", "rgb(0 0 0 / 0.6)"),
    pill: mask,
    pillEdge: pick(mask, mix(mask, silk, 0.16), mix(mask, silk, 0.2)),
    glyph: pick(mask, mix(chip, chipInk, 0.7), mix(chip, chipInk, 0.66)),
    grid: pick(mask, mix(mask, silk, 0.16), mix(mask, silk, 0.14)),
  };
  cache.set(colors, found);
  return found;
}

/** World units between two ground dots. */
export const DOT_STEP = 24;
/** Ground dots fade in between these screen spacings, in CSS px. */
export const DOT_FADE = [10, 18] as const;

/** Dot strength for a camera zoom: 0 when the dots would be too dense to read. */
export function dotStrength(zoom: number) {
  const spacing = DOT_STEP * zoom;
  const t = Math.max(0, Math.min(1, (spacing - DOT_FADE[0]) / (DOT_FADE[1] - DOT_FADE[0])));
  return t * t * (3 - 2 * t);
}
