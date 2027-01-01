import { frameBounds } from "../input/camera";
import type { BoardModel, Camera } from "../model/board";
import { BoardMotion, breatheAlpha } from "./motion";
import type { NodeStateView } from "./node-state";
import { type PaintPalette, paintPalette, resolvePaint, rgbCss, roundedBox } from "./paint-state";
import { type BoardColors, type DisplayOptions, type Primitive, scenePrimitives } from "./scene";
import { boardTones, DOT_STEP, dotStrength } from "./tones";

export const cssBoardColors: BoardColors = {
  mask: "var(--mask)",
  maskRaised: "var(--mask-raised)",
  silk: "var(--silk)",
  silkMuted: "var(--silk-muted)",
  copper: "var(--copper)",
  copperHot: "var(--copper-hot)",
  pad: "var(--pad)",
  chip: "var(--chip)",
  chipInk: "var(--chip-ink)",
  signal: "var(--signal)",
  ok: "var(--ok)",
  warn: "var(--warn)",
  hot: "var(--hot)",
  fail: "var(--fail)",
};

function xml(value: string): string {
  return value.replace(
    /[&<>"']/g,
    (character) =>
      ({
        "&": "&amp;",
        "<": "&lt;",
        ">": "&gt;",
        '"': "&quot;",
        "'": "&apos;",
      })[character] ?? "",
  );
}

/** Serialize the same world-space paths and labels used by both live renderers. */
export function primitivesSvg(
  primitives: readonly Primitive[],
  colors?: BoardColors,
  states?: NodeStateView,
  time = 1e9,
): string {
  const read = (color: string) => {
    if (!/^#[0-9a-f]{6}$/i.test(color))
      throw new Error("Static heat needs resolved six-digit RGB colors.");
    return [1, 3, 5].map((at) => Number.parseInt(color.slice(at, at + 2), 16) / 255);
  };
  let palette: PaintPalette | undefined;
  const resolved = () => {
    if (!colors) throw new Error("Static heat needs a resolved board theme.");
    palette ??= paintPalette(colors, read);
    return palette;
  };
  const round = (value: number) => Math.round(value * 100) / 100;
  return primitives
    .map((item) => {
      const paint = resolvePaint(
        item,
        states,
        time,
        resolved,
        read,
        colors?.hot ?? "",
        colors?.warn,
      );
      if (!paint) return "";
      const color = paint.color ? rgbCss(paint.color) : (paint.css ?? item.color);
      const alpha =
        item.kind === "path" && item.motion?.kind === "breathe"
          ? breatheAlpha(item.motion.start, time) * (item.width > 4 ? 0.35 : 1)
          : paint.alpha;
      const opacity = alpha === undefined ? "" : ` opacity="${round(alpha)}"`;
      if (item.kind === "text")
        return `<text${item.align === "center" ? ' text-anchor="middle"' : ""} x="${round(item.point.x)}" y="${round(item.point.y)}" fill="${xml(color)}" font-family="system-ui, sans-serif" font-size="${round(item.size)}" font-weight="${item.weight ?? 400}"${opacity}>${xml(item.text)}</text>`;
      // A still image shows a march as plain dashes.
      const pattern = item.dash ?? (item.motion?.kind === "march" ? [8, 6] : undefined);
      const dash = pattern ? ` stroke-dasharray="${pattern.join(" ")}"` : "";
      const node = item.nodeId ? ` data-node="${xml(item.nodeId)}"` : "";
      const fill = item.fill ? (paint.fill ? rgbCss(paint.fill) : item.fill) : "none";
      const stroke =
        item.width > 0 ? ` stroke="${xml(color)}" stroke-width="${round(item.width)}"` : "";
      const box = roundedBox(item);
      if (box) {
        const blur = item.blur ? ` style="filter:blur(${item.blur}px)"` : "";
        return `<rect${node} x="${round(box.x)}" y="${round(box.y)}" width="${round(box.w)}" height="${round(box.h)}" rx="${round(box.r)}" fill="${xml(fill)}"${stroke}${opacity}${blur}/>`;
      }
      const d = (paint.points ?? item.points)
        .map((point, index) => `${index ? "L" : "M"}${round(point.x)} ${round(point.y)}`)
        .join("");
      return `<path${node} d="${d}${item.closed ? "Z" : ""}" fill="${xml(fill)}"${stroke} stroke-linecap="round" stroke-linejoin="round"${dash}${opacity}/>`;
    })
    .join("");
}

/** Faint ground dots as an SVG pattern, the same grid as the GPU pass. */
export function groundSvg(camera: Camera, color: string): string {
  const strength = dotStrength(camera.zoom);
  if (strength <= 0) return "";
  const r = (value: number) => Math.round(value * 1000) / 1000;
  const id = `board-dots-${r(camera.zoom)}-${r(camera.x)}-${r(camera.y)}`.replace(/\./g, "_");
  const half = DOT_STEP / 2;
  return `<defs><pattern id="${id}" x="${-half}" y="${-half}" width="${DOT_STEP}" height="${DOT_STEP}" patternUnits="userSpaceOnUse" patternTransform="translate(${r(camera.x)} ${r(camera.y)}) scale(${r(camera.zoom)})"><circle cx="${half}" cy="${half}" r="${r(0.85 / camera.zoom)}" fill="${xml(color)}" opacity="${r(strength)}"/></pattern></defs><rect width="100%" height="100%" fill="url(#${id})"/>`;
}

export function boardSvg(
  model: BoardModel,
  width: number,
  height: number,
  options: Partial<DisplayOptions> & { padding?: number; label?: string; camera?: Camera } = {},
): { svg: string; camera: Camera } {
  if (![width, height].every((value) => Number.isFinite(value) && value > 0))
    throw new RangeError("SVG dimensions must be positive.");
  const camera =
    options.camera ?? frameBounds(model.scene.bounds(), width, height, options.padding ?? 32);
  if (![camera.x, camera.y, camera.zoom].every(Number.isFinite))
    throw new RangeError("The SVG camera must be finite.");
  const colors = options.colors ?? cssBoardColors;
  const motion = options.motion ?? new BoardMotion(model.scene, 0);
  if (options.metrics && !options.motion) motion.gauges(options.metrics, 0, true);
  const paths = primitivesSvg(
    scenePrimitives(model, {
      ...options,
      motion,
      colors,
      zoom: options.zoom ?? camera.zoom,
    }),
    colors,
    motion,
  );
  return {
    camera,
    svg: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}" role="img" aria-label="${xml(options.label ?? "System board")}"><rect width="100%" height="100%" fill="${xml(colors.mask)}"/>${options.grid === false ? "" : groundSvg(camera, boardTones(colors).grid)}<g data-camera="" transform="translate(${camera.x} ${camera.y}) scale(${camera.zoom})">${paths}</g></svg>`,
  };
}
