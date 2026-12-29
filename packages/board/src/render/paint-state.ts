import type { Point } from "../doc/schema";
import { mixColor } from "./heat-color";
import {
  crackValue,
  dimValue,
  failValue,
  heatValue,
  meterValue,
  type NodeStateView,
  queueValue,
  ROLE,
  STATE_FLOATS,
} from "./node-state";
import type { BoardColors, Primitive } from "./scene";

type Rgb = readonly number[];
export interface PaintPalette {
  /** The state color of a hot part. */
  hot: Rgb;
  /** The strongest ink: a busy link turns toward it. */
  link: Rgb;
  mask: Rgb;
}
export interface ResolvedPaint {
  /** Replacement stroke or text color, if the state changes it. */
  color?: Rgb;
  /** Replacement color token, used as is. A static export can keep CSS variables. */
  css?: string;
  /** Replacement fill color, if the state changes it. */
  fill?: Rgb;
  /** Opacity from state, 0 to 1. */
  alpha?: number;
  /** Shortened points for meters and cracks. */
  points?: Point[];
}

/** Colors are read only when a visible mix needs them, so unused tokens may stay CSS variables. */
export function paintPalette(colors: BoardColors, read: (css: string) => Rgb): PaintPalette {
  return {
    get hot() {
      return read(colors.hot);
    },
    get link() {
      return read(colors.copperHot);
    },
    get mask() {
      return read(colors.mask);
    },
  };
}

const smoothstep = (a: number, b: number, x: number) => {
  const t = Math.max(0, Math.min(1, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

const partial = (points: readonly Point[], fraction: number): Point[] => {
  const a = points[0],
    b = points[1];
  if (!a || !b) return points.slice();
  return [a, { x: a.x + (b.x - a.x) * fraction, y: a.y + (b.y - a.y) * fraction }];
};

/**
 * Evaluate state roles for Canvas and SVG, the same way the GPU shader does.
 * Returns null for a primitive that is hidden in this state. A palette is needed only
 * when a color mix is visible; `palette` is called lazily for that case.
 */
export function resolvePaint(
  item: Primitive,
  states: NodeStateView | undefined,
  time: number,
  palette: () => PaintPalette,
  read: (css: string) => Rgb,
  hotMeter: string,
  warnMeter = hotMeter,
): ResolvedPaint | null {
  const role = item.role ?? ROLE.none;
  if (role === ROLE.shadow) return null;
  const slot = item.slot ?? -1;
  if (!states || slot < 0 || slot >= states.slots) {
    // Without state, measured parts of a package do not exist yet.
    return role === ROLE.meter ||
      role === ROLE.crack ||
      role === ROLE.queue ||
      role === ROLE.track ||
      role === ROLE.glow
      ? null
      : {};
  }
  const data = states.data;
  const result: ResolvedPaint = {};
  let fail = failValue(data, slot, time);
  const dim = dimValue(data, slot, time);
  if (role === ROLE.glow) {
    const glow = smoothstep(0.62, 1, heatValue(data, slot, time));
    if (glow <= 0.003) return null;
    result.alpha = 0.7 * glow;
  } else if (role === ROLE.edge) {
    const hot = smoothstep(0.8, 1, heatValue(data, slot, time));
    if (hot > 0) result.color = mixColor(read(item.color), palette().hot, hot);
  } else if (role === ROLE.trace) {
    const load = heatValue(data, slot, time);
    if (load > 0) result.color = mixColor(read(item.color), palette().link, 0.55 * load);
  } else if (role === ROLE.track) {
    if ((data[slot * STATE_FLOATS + 5] ?? -1) < 0) return null;
  } else if (role === ROLE.meter) {
    const meter = meterValue(data, slot, time);
    if (meter <= 0.002 || item.kind !== "path") return null;
    result.points = partial(item.points, meter);
    if (meter >= 0.995) result.css = hotMeter;
    else if (meter >= 0.8) result.css = warnMeter;
  } else if (role === ROLE.crack) {
    const crack = crackValue(data, slot, time) * 5 - (item.index ?? 0);
    if (crack <= 0 || item.kind !== "path") return null;
    result.points = partial(item.points, Math.min(1, crack));
    fail = 0;
  } else if (role === ROLE.queue) {
    if ((item.index ?? 0) >= queueValue(data, slot, time)) return null;
  }
  if (fail > 0 && role !== ROLE.trace) {
    const p = palette();
    const gray = (rgb: Rgb) => {
      const luma = (rgb[0] ?? 0) * 0.2126 + (rgb[1] ?? 0) * 0.7152 + (rgb[2] ?? 0) * 0.0722;
      return mixColor(mixColor(rgb, [luma, luma, luma], 1), p.mask, 0.35);
    };
    const base = result.color ?? read(result.css ?? item.color);
    result.color = mixColor(base, gray(base), fail);
    if (item.kind === "path" && item.fill) {
      const fill = result.fill ?? read(item.fill);
      result.fill = mixColor(fill, gray(fill), fail);
    }
  }
  if (dim > 0 && (role === ROLE.meter || role === ROLE.trim || role === ROLE.trace)) {
    const p = palette();
    result.color = mixColor(result.color ?? read(result.css ?? item.color), p.mask, 0.5 * dim);
  }
  return result;
}

export const rgbCss = (rgb: Rgb) => `rgb(${[0, 1, 2].map((i) => (rgb[i] ?? 0) * 255).join(" ")})`;

/** The box of a rounded box primitive, or undefined for a plain path. */
export function roundedBox(item: Primitive) {
  if (item.kind !== "path" || item.radius === undefined || !item.closed || item.points.length !== 4)
    return undefined;
  let x0 = Infinity,
    y0 = Infinity,
    x1 = -Infinity,
    y1 = -Infinity;
  for (const point of item.points) {
    x0 = Math.min(x0, point.x);
    y0 = Math.min(y0, point.y);
    x1 = Math.max(x1, point.x);
    y1 = Math.max(y1, point.y);
  }
  const w = x1 - x0,
    h = y1 - y0;
  return { x: x0, y: y0, w, h, r: Math.max(0, Math.min(item.radius, w / 2, h / 2)) };
}
