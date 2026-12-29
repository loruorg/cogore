import type { Page } from "@playwright/test";
import { portraitBoard, portraitQuery } from "../../../apps/web/src/features/play/portrait";
import { frameBounds } from "../../../packages/board/src/input/camera";
import source from "../../../packages/content/levels/signal/signal-01.json" with { type: "json" };

export type Rect = { x: number; y: number; w: number; h: number; zone?: boolean };

/** World rects of the first level parts and zones. Phones held upright turn the board. */
export async function firstLevelRects(page: Page): Promise<Record<string, Rect>> {
  const portrait = await page.evaluate((query) => matchMedia(query).matches, portraitQuery);
  const given = (
    portrait ? portraitBoard(source.given as never) : source.given
  ) as typeof source.given;
  return Object.fromEntries([
    ...given.parts.map((part) => [part.id, { x: part.x, y: part.y, w: 144, h: 88 }]),
    ...given.zones.map((zone) => [
      zone.id,
      { x: zone.x, y: zone.y, w: zone.w, h: zone.h, zone: true },
    ]),
  ]);
}

/**
 * The camera that "Fit" gives for these rects, in the board area free of page panels.
 * A narrow board frames only the 40 px header of a zone rect, not its empty lower part.
 */
export async function fittedCamera(page: Page, rects: Rect[]) {
  // The same visible area as the board: the floating panels cover each side.
  const size = await page.locator(".board-surface").evaluate((element) => {
    const style = getComputedStyle(element);
    const side = (name: string) =>
      Number.parseFloat(style.getPropertyValue(`--board-occluded-${name}`)) || 0;
    return {
      width: element.clientWidth,
      height: element.clientHeight,
      top: side("top"),
      left: side("left"),
      right: side("right"),
      bottom: side("bottom"),
    };
  });
  const framed =
    size.width < 640
      ? rects.map((rect) => (rect.zone ? { ...rect, h: Math.min(rect.h, 40) } : rect))
      : rects;
  const x = Math.min(...framed.map((rect) => rect.x)),
    y = Math.min(...framed.map((rect) => rect.y));
  const bounds = {
    x,
    y,
    w: Math.max(...framed.map((rect) => rect.x + rect.w)) - x,
    h: Math.max(...framed.map((rect) => rect.y + rect.h)) - y,
  };
  const width = Math.max(80, size.width - size.right - size.left),
    height = Math.max(80, size.height - size.bottom - size.top);
  const camera = frameBounds(
    bounds,
    width,
    height,
    Math.min(size.width < 640 ? 16 : 56, width / 8, height / 8),
  );
  return { ...camera, x: camera.x + size.left, y: camera.y + size.top };
}

/** The zoom readout (sandbox board controls, or the play zoom group). Phones hide it, but it keeps its text. */
export const zoomLevel = (page: Page) =>
  page.locator('output[aria-label="Zoom"], .play-zoom-value').first();
