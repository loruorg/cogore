/** Run by hand after changing a still. Pass a destination to render outside the checkout. */
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire, registerHooks } from "node:module";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "@playwright/test";
import {
  imageIds,
  inputs,
  labsRoot,
  root,
  styles,
} from "../apps/web/src/features/labs/kit/image-inputs.ts";
import { cardMark } from "./mark-assets.mjs";

const output = resolve(process.argv[2] ?? labsRoot);
const requireWeb = createRequire(join(root, "apps/web/package.json"));
const sharp = createRequire(requireWeb.resolve("astro"))("sharp");
const base = pathToFileURL(labsRoot).href;
// The browser gets the expanded styles. Node loads only the drawing functions.
registerHooks({
  resolve(name, context, next) {
    if (context.parentURL?.startsWith(base) && name.startsWith(".") && !/\.(ts|css)$/.test(name))
      return next(`${name}.ts`, context);
    return next(name, context);
  },
  load(url, context, next) {
    if (url.startsWith(base) && url.endsWith(".css"))
      return { shortCircuit: true, format: "module", source: "" };
    return next(url, context);
  },
});
function css(path) {
  return readFileSync(path, "utf8").replace(/@import "(.+?)";/g, (_, name) =>
    css(resolve(dirname(path), name)),
  );
}
const font = readFileSync(join(root, "packages/ui/fonts/geist/geist-latin.woff2")).toString(
  "base64",
);
const browser = await chromium.launch();
const records = {};
try {
  const page = await browser.newPage({
    viewport: { width: 1200, height: 630 },
    colorScheme: "dark",
    reducedMotion: "reduce",
  });
  for (const id of imageIds) {
    const { meta } = await import(`${base}${id}/meta.ts`);
    const { still } = await import(`${base}${id}/still.ts`);
    await page.setContent(`<!doctype html><html lang="en"><head><meta charset="utf-8"><style>
   @font-face{font-family:Lab;src:url(data:font/woff2;base64,${font});font-weight:400 900}
   ${styles(id).map(css).join("\n")}
   *{box-sizing:border-box}
   body{margin:0;background:var(--mask);color:var(--silk);font-family:Lab,sans-serif;line-height:1.4}
   :root{--font-ui:Lab,sans-serif}
   h1,p,dl,dd,figure,fieldset{margin:0}
   button,input{font:inherit;color:inherit;padding:0;background:transparent;border:0}
   header{position:absolute;top:56px;left:60px;display:flex;align-items:center;gap:12px;font-size:34px;font-weight:620}
   h1{position:absolute;left:60px;top:54%;transform:translateY(-50%);width:475px;font-size:64px;font-weight:620;line-height:1.08;text-wrap:balance}
   .lab{position:absolute;left:865px;top:315px;width:480px;padding:0;background:transparent;transform-origin:center}
   .lab-stage{margin:0}
   .sr-only{position:absolute;clip-path:inset(50%);height:1px;width:1px;overflow:hidden}
   </style></head><body>
   <header><svg viewBox="0 0 96 96" fill="var(--silk)" width="54" height="54">${cardMark}</svg>Cogore</header>
   <h1></h1><div class="lab"><div class="lab-stage" data-lab="${id}">${still()}</div></div>
   </body></html>`);
    await page.evaluate(async (title) => {
      const heading = document.querySelector("h1");
      heading.textContent = title;
      await document.fonts.ready;
      for (
        let size = 64;
        size > 36 && (heading.scrollWidth > 475 || heading.offsetHeight > 356);
        size--
      )
        heading.style.fontSize = `${size}px`;
      const lab = document.querySelector(".lab");
      lab.style.transform = `translate(-50%,-50%) scale(${Math.min(570 / lab.scrollWidth, 530 / lab.scrollHeight)})`;
    }, meta.title);
    const raw = await page.screenshot();
    let png;
    for (const colours of [96, 64, 48, 32, 24, 16]) {
      png = await sharp(raw)
        .png({ palette: true, colours, dither: 0, compressionLevel: 9 })
        .toBuffer();
      if (png.length <= 40000) break;
    }
    if (png.length > 40000) throw new Error(`${id} exceeds 40 kB. Reduce the detail.`);
    records[id] = {
      alt: meta.title,
      source: inputs(id),
      sha256: createHash("sha256").update(png).digest("hex"),
    };
    mkdirSync(join(output, id), { recursive: true });
    writeFileSync(join(output, id, "preview.png"), png);
  }
  writeFileSync(join(output, "previews.json"), `${JSON.stringify(records, null, 2)}\n`);
  console.log(`Rendered ${imageIds.length} lab pictures.`);
} finally {
  await browser.close();
}
