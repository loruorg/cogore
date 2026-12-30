import type { roundedBox } from "./paint-state";

type Box = NonNullable<ReturnType<typeof roundedBox>>;
/** One board shows a few part sizes and colors. A zoom replaces them all. */
const MAX_PICTURES = 96;

/**
 * Shadows and halos on a 2D canvas. A blur is slow, so each one is drawn once and then
 * copied in every frame. `blur` is in canvas pixels, and `scale` is canvas pixels per unit.
 */
export class CanvasShadows {
  private readonly pictures = new Map<string, HTMLCanvasElement>();

  private picture(box: Box, fill: string, blur: number, scale: number, pad: number) {
    const key = `${box.w}|${box.h}|${box.r}|${fill}|${blur}|${scale}`;
    const known = this.pictures.get(key);
    if (known) return known;
    const canvas = document.createElement("canvas");
    canvas.width = Math.ceil(box.w * scale) + pad * 2;
    canvas.height = Math.ceil(box.h * scale) + pad * 2;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.filter = `blur(${blur}px)`;
    ctx.fillStyle = fill;
    ctx.setTransform(scale, 0, 0, scale, pad, pad);
    ctx.beginPath();
    ctx.roundRect(0, 0, box.w, box.h, box.r);
    ctx.fill();
    if (this.pictures.size >= MAX_PICTURES) this.pictures.clear();
    this.pictures.set(key, canvas);
    return canvas;
  }

  /** Draw at the current transform, which has the same `scale` on both axes. */
  draw(ctx: CanvasRenderingContext2D, box: Box, fill: string, blur: number, scale: number) {
    const pad = Math.ceil(blur * 3);
    const picture = this.picture(box, fill, blur, scale, pad);
    if (!picture) return;
    ctx.drawImage(
      picture,
      box.x - pad / scale,
      box.y - pad / scale,
      picture.width / scale,
      picture.height / scale,
    );
  }
}
