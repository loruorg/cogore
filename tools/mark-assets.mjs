import { writeFile } from "node:fs/promises";
import { mark, smallMark } from "../packages/ui/src/mark.ts";
import { oxblood, whiteMask } from "../packages/ui/src/themes/index.ts";

const night = oxblood.colors,
  day = whiteMask.colors;
const tones = (colors) => `svg{fill:${colors.silk}}.shade{fill:${colors["silk-muted"]}}`;
function paths(frame) {
  return `<path class="shade" d="${frame.body}"/><path d="${frame.wing}"/><path d="${frame.head}"/><path class="shade" d="${frame.beak}"/>`;
}

// A card inherits its ink and supplies one second tone on both shaded surfaces.
export const cardMark = `<g fill-rule="evenodd">${paths(mark).replaceAll('class="shade"', `fill="${night["silk-muted"]}"`)}</g>`;
export const icon = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96" fill-rule="evenodd">
<title>Cogore</title>
<style>${tones(day)}@media(prefers-color-scheme:dark){${tones(night)}}.small{display:none}@media(max-width:16px){.small{display:inline}.regular{display:none}}</style>
<g class="regular">${paths(mark)}</g>
<g class="small" transform="scale(6)">${paths(smallMark)}</g>
</svg>`;

// Keep all four corners of the maskable bird inside the central safe circle.
export function appIcon(size, maskable = false) {
  const scale = maskable ? 0.59 : 0.765;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 96 96"><rect width="96" height="96" fill="${night.mask}"/><g fill="${night.silk}" fill-rule="evenodd" transform="translate(48 48) scale(${scale}) translate(-47 -48)">${cardMark}</g></svg>`;
}

if (import.meta.main) {
  const { chromium } = await import("@playwright/test");
  const browser = await chromium.launch();
  const publicDir = new URL("../apps/web/public/", import.meta.url);
  try {
    await writeFile(new URL("icon.svg", publicDir), `${icon}\n`);
    await writeFile(new URL("../crates/render/src/jay.svg", import.meta.url), `${cardMark}\n`);
    const page = await browser.newPage({ deviceScaleFactor: 1 });
    for (const [name, size] of [
      ["chip-192", 192],
      ["chip-512", 512],
      ["apple-touch-icon", 180],
      ["maskable-512", 512],
    ]) {
      await page.setViewportSize({ width: size, height: size });
      await page.setContent(
        `<style>body{margin:0}</style>${appIcon(size, name === "maskable-512")}`,
      );
      await writeFile(new URL(`icons/${name}.png`, publicDir), await page.screenshot());
    }
  } finally {
    await browser.close();
  }
}
