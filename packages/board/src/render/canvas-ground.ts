import type { Camera } from "../model/board";
import { DOT_STEP } from "./tones";

/** The dotted ground of a 2D canvas. Thousands of dots are slow, so a zoom draws them once. */
export class CanvasGround {
  private picture: HTMLCanvasElement | undefined;
  private key = "";

  /** Draw over a canvas of `width` by `height` CSS pixels. `strength` is the opacity. */
  draw(
    ctx: CanvasRenderingContext2D,
    camera: Camera,
    width: number,
    height: number,
    dpr: number,
    color: string,
    strength: number,
  ) {
    const step = DOT_STEP * camera.zoom;
    const wide = width + step * 2,
      high = height + step * 2;
    const key = `${step}|${width}|${height}|${dpr}|${color}`;
    if (key !== this.key || !this.picture) {
      this.picture ??= document.createElement("canvas");
      this.picture.width = Math.ceil(wide * dpr);
      this.picture.height = Math.ceil(high * dpr);
      const ground = this.picture.getContext("2d");
      if (!ground) return;
      this.key = key;
      ground.setTransform(dpr, 0, 0, dpr, 0, 0);
      ground.fillStyle = color;
      ground.beginPath();
      for (let x = step; x <= wide; x += step)
        for (let y = step; y <= high; y += step) {
          ground.moveTo(x + 0.85, y);
          ground.arc(x, y, 0.85, 0, Math.PI * 2);
        }
      ground.fill();
    }
    // The first dot of the picture is one step inside, so a pan only moves the picture.
    const left = camera.x - Math.ceil(camera.x / step) * step - step,
      top = camera.y - Math.ceil(camera.y / step) * step - step;
    ctx.globalAlpha = strength;
    ctx.drawImage(this.picture, left, top, this.picture.width / dpr, this.picture.height / dpr);
    ctx.globalAlpha = 1;
  }
}
