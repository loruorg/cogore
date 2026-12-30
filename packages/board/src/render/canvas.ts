import type { Camera } from "../model/board";
import { CanvasGround } from "./canvas-ground";
import { CanvasShadows } from "./canvas-shadow";
import { boardColor } from "./color";
import { breatheAlpha, MARCH_DASH, MARCH_GAP } from "./motion";
import type { NodeStateView } from "./node-state";
import { type PaintPalette, paintPalette, resolvePaint, rgbCss, roundedBox } from "./paint-state";
import type { RenderQuality } from "./quality";
import { type BoardColors, type Primitive, textWidth } from "./scene";
import { boardTones, dotStrength } from "./tones";
import type { Traffic } from "./traffic";
import { drawCanvasTraffic } from "./traffic-canvas";

export interface BoardRenderer<Surface = HTMLCanvasElement> {
  canvas: Surface;
  /** Keep scheduling frames while a nonblocking buffer resize is pending. */
  readonly pendingResize?: boolean;
  resize(width: number, height: number, dpr: number): void;
  draw(
    primitives: Primitive[],
    camera: Camera,
    background: string,
    traffic?: Traffic,
    colors?: BoardColors,
    quality?: RenderQuality,
    sceneTime?: number,
    states?: NodeStateView,
  ): void;
  destroy(): void;
}

/**
 * The first picture uses a CPU surface, because it must not wait for GPU setup. A canvas that
 * stays (`lasting`) lets the browser use its graphics hardware.
 */
export function canvasRenderer(canvas: HTMLCanvasElement, lasting = false): BoardRenderer {
  const ctx = canvas.getContext("2d", { willReadFrequently: !lasting });
  if (!ctx) throw new Error("Canvas is not available.");
  let dpr = 1,
    width = 0,
    height = 0;
  let theme: BoardColors | undefined;
  let palette: PaintPalette | undefined;
  const shadows = new CanvasShadows(),
    ground = new CanvasGround();
  const parsed = new Map<string, readonly number[]>();
  const read = (css: string) => {
    let rgb = parsed.get(css);
    if (!rgb) {
      rgb = boardColor(css);
      parsed.set(css, rgb);
    }
    return rgb;
  };
  return {
    canvas,
    resize(w, h, ratio) {
      width = w;
      height = h;
      dpr = ratio;
      canvas.width = Math.round(w * ratio);
      canvas.height = Math.round(h * ratio);
      canvas.style.width = `${w}px`;
      canvas.style.height = `${h}px`;
    },
    draw(primitives, camera, background, traffic, colors, quality, sceneTime = 1e9, states) {
      if (colors && theme !== colors) {
        theme = colors;
        palette = paintPalette(colors, read);
      }
      const resolved = () => {
        if (!palette) throw new Error("The board theme is not resolved.");
        return palette;
      };
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.fillStyle = background;
      ctx.fillRect(0, 0, width, height);
      const strength = colors ? dotStrength(camera.zoom) : 0;
      // Faint ground dots, the same grid as the GPU pass.
      if (colors && strength > 0)
        ground.draw(ctx, camera, width, height, dpr, boardTones(colors).grid, strength);
      ctx.translate(camera.x, camera.y);
      ctx.scale(camera.zoom, camera.zoom);
      ctx.lineJoin = "round";
      ctx.lineCap = "round";
      for (const item of primitives) {
        const paint = resolvePaint(
          item,
          states,
          sceneTime,
          resolved,
          read,
          colors?.hot ?? "#000",
          colors?.warn,
        );
        if (!paint) continue;
        const color = paint.color ? rgbCss(paint.color) : (paint.css ?? item.color);
        ctx.globalAlpha = paint.alpha ?? 1;
        if (item.kind === "text") {
          ctx.textAlign = item.align ?? "left";
          ctx.fillStyle = color;
          ctx.font = `${item.weight ?? 400} ${item.size}px system-ui, sans-serif`;
          // Some system fonts are wider at small sizes than the size that the layout measures.
          const room = textWidth(item.text, item.size, item.weight ?? 400);
          ctx.fillText(item.text, item.point.x, item.point.y, room);
          continue;
        }
        ctx.beginPath();
        const box = roundedBox(item);
        if (box && item.fill && item.blur) {
          const fill = paint.fill ? rgbCss(paint.fill) : item.fill;
          shadows.draw(ctx, box, fill, item.blur, dpr * camera.zoom);
          continue;
        }
        // `roundRect` closes its own path. A second close draws a dot at the corner.
        if (box) ctx.roundRect(box.x, box.y, box.w, box.h, box.r);
        else {
          (paint.points ?? item.points).forEach((point, index) => {
            if (index) ctx.lineTo(point.x, point.y);
            else ctx.moveTo(point.x, point.y);
          });
          if (item.closed) ctx.closePath();
        }
        if (item.fill) {
          ctx.fillStyle = paint.fill ? rgbCss(paint.fill) : item.fill;
          if (item.blur) {
            // Shadows and halos: a blurred fill, sized in CSS px.
            ctx.filter = `blur(${item.blur}px)`;
            ctx.fill();
            ctx.filter = "none";
            continue;
          }
          ctx.fill();
        }
        // A zero width is a fill only. Canvas would keep the previous width instead.
        if (item.width <= 0) continue;
        ctx.strokeStyle = color;
        ctx.lineWidth = item.width;
        if (item.motion?.kind === "breathe") {
          ctx.globalAlpha =
            breatheAlpha(item.motion.start, sceneTime) * (item.width > 4 ? 0.35 : 1);
          ctx.setLineDash([]);
        } else if (item.motion?.kind === "march") {
          // Screen-sized dashes that move along the stroke, as in the GPU shader.
          const period = (MARCH_DASH + MARCH_GAP) / camera.zoom;
          const elapsed = sceneTime - item.motion.start;
          const shift =
            elapsed > 1e8 ? 0 : Math.max(0, elapsed) % Math.max(1200, item.motion.cycle);
          ctx.setLineDash([MARCH_DASH / camera.zoom, MARCH_GAP / camera.zoom]);
          ctx.lineDashOffset = (-shift / Math.max(1200, item.motion.cycle)) * period;
        } else {
          ctx.setLineDash(item.dash ?? []);
          ctx.lineDashOffset = 0;
        }
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
      if (traffic && colors)
        drawCanvasTraffic(ctx, traffic, camera, colors, quality?.density, quality?.streamThreshold);
    },
    destroy() {
      canvas.remove();
    },
  };
}
