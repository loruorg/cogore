/**
 * Link previews of the main pages, drawn from the pages themselves. Run by hand after a
 * visible change, with the site open on a server:
 *
 *   node tools/page-images.mjs http://127.0.0.1:4321 [output folder] [card IDs...]
 */
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";
import { chromium } from "@playwright/test";
import { cardMark } from "./mark-assets.mjs";

const root = resolve(import.meta.dirname, "..");
const base = process.argv[2];
if (!base) throw new Error("Give the address of a running site, for example http://127.0.0.1:4321");
const output = resolve(process.argv[3] ?? join(root, "apps/web/src/features/previews"));
const requireWeb = createRequire(join(root, "apps/web/package.json"));
const sharp = createRequire(requireWeb.resolve("astro"))("sharp");
const font = readFileSync(join(root, "packages/ui/fonts/geist/geist-latin.woff2")).toString(
  "base64",
);
const hideTrain =
  ".train-actions,[data-status],[data-notice],[data-reference]{display:none!important}";

const curricula = (kind) =>
  readdirSync(join(root, "packages/content/study", `${kind}s`))
    .filter((name) => name.endsWith(".yaml"))
    .map((name) => {
      const text = readFileSync(join(root, "packages/content/study", `${kind}s`, name), "utf8");
      return { kind, id: name.slice(0, -5), title: /^title: *["']?(.+?)["']? *$/m.exec(text)?.[1] };
    });
/** What each picture shows: an element of a page, with changes that only the picture needs. */
const cards = [
  {
    id: "home",
    title: "Learn to pretrain language models",
    page: "/",
    show: "[data-home-train]",
    css: hideTrain,
    async act(page) {
      await page.locator("[data-home-train] [data-start]").click();
      await page.waitForFunction(
        () => document.querySelector("[data-home-train]")?.dataset.phase === "done",
        null,
        { timeout: 90_000 },
      );
      await page.waitForTimeout(1500);
    },
  },
  {
    id: "train",
    title: "Teach Jay to write",
    page: "/",
    show: "[data-home-train]",
    css: hideTrain,
  },
  { id: "run", title: "Keep the run alive", page: "/run", show: ".run-cluster" },
  {
    id: "estimate",
    title: "Daily estimate",
    page: "/estimate",
    show: ".est-form",
  },
  {
    id: "paths",
    title: "Learning paths",
    page: "/",
    show: ".landing-paths",
    css: ".landing-paths{inline-size:620px!important;grid-template-columns:repeat(4,1fr)!important;gap:44px 36px!important}.landing-paths li{grid-area:auto!important}.landing-paths li:nth-child(n+9),.landing-paths a>span{display:none!important}.landing-paths a{display:block!important;padding:0!important;min-block-size:0!important;background:none!important;box-shadow:none!important}.landing-paths svg{inline-size:100%!important;block-size:auto!important;margin:0!important}",
  },
  {
    id: "lessons",
    title: "Every stage of a model's life",
    page: "/",
    show: ".stages",
    css: ".stages{display:grid!important;inline-size:900px!important;grid-template-columns:repeat(2,1fr)!important;gap:28px!important}.stage{display:block!important;min-block-size:0!important;margin:0!important;padding:0!important}.stage:nth-child(n+7),.stage-text{display:none!important}.stage *{position:static!important}",
  },
  {
    id: "labs",
    title: "Labs that you can break",
    page: "/labs",
    show: "#pretraining .lab-tiles",
    css: "#pretraining .lab-tiles{inline-size:760px!important;grid-template-columns:repeat(2,1fr)!important;gap:20px!important}#pretraining li:nth-child(n+5),.lab-tile-title,.lab-tile-goal{display:none!important}.lab-tile-view{margin:0!important}",
  },
  {
    id: "map",
    title: "Fix systems that melt",
    page: "/",
    show: ".landing-game .hero-board, .landing-game figure",
  },
  {
    id: "courses",
    title: "Courses",
    page: "/courses",
    show: ".paths",
    css: ".paths{inline-size:620px!important;grid-template-columns:repeat(4,1fr)!important;gap:36px!important;margin:0!important}.paths article{display:block!important;grid-area:auto!important;margin:0!important}.paths article:nth-of-type(n+9),.paths-copy,.paths-action{display:none!important}.paths-path{display:block!important}.paths .path-emblem{inline-size:100%!important;block-size:auto!important;margin:0!important}",
  },
  ...[...curricula("path"), ...curricula("course")].map(({ kind, id, title }) => ({
    id: `${kind}-${id}`,
    title,
    page: `/${kind}s/${id}`,
    show: ".path-name svg",
    small: true,
  })),
];

const requested = new Set(process.argv.slice(4));
const selected = cards.filter(({ id }) => !requested.size || requested.has(id));
if (requested.size && selected.length !== requested.size)
  throw new Error("Unknown card ID. Check the page name.");
const browser = await chromium.launch();
const manifest = join(output, "previews.json");
const record =
  requested.size && existsSync(manifest) ? JSON.parse(readFileSync(manifest, "utf8")) : {};
mkdirSync(output, { recursive: true });
async function draw({ id, title, page: address, show, css = "", act, small }) {
  const context = await browser.newContext({
    viewport: { width: 1440, height: 1000 },
    colorScheme: "dark",
    reducedMotion: act ? "no-preference" : "reduce",
    deviceScaleFactor: small ? 4 : 2,
  });
  try {
    const page = await context.newPage();
    await page.routeWebSocket(/.*/, () => {});
    await page.goto(base + address, { waitUntil: "domcontentloaded", timeout: 60_000 });
    if (!small) await page.waitForTimeout(3500);
    await act?.(page);
    await page.addStyleTag({ content: `.site-header{display:none!important}${css}` });
    const part = page.locator(show).first();
    await part.scrollIntoViewIfNeeded();
    await page.waitForTimeout(300);
    const picture = (await part.screenshot({ animations: "disabled" })).toString("base64");
    const card = await context.newPage();
    await card.setViewportSize({ width: 1200, height: 630 });
    await card.setContent(`<!doctype html><html lang="en"><style>
      @font-face{font-family:Card;src:url(data:font/woff2;base64,${font});font-weight:400 900}
      *{box-sizing:border-box;margin:0}
      body{width:1200px;height:630px;background:#050505;color:#f5f5f5;font-family:Card}
      header{position:absolute;top:56px;left:60px;display:flex;align-items:center;gap:12px;font-size:34px;font-weight:700}
      h1{position:absolute;left:60px;top:54%;transform:translateY(-50%);width:500px;font-size:72px;font-weight:650;line-height:1.05;text-wrap:balance}
      div{position:absolute;left:600px;right:50px;top:50px;bottom:50px;display:grid;place-items:center}
      img{max-width:${small ? 360 : 550}px;max-height:${small ? 380 : 530}px}
    </style><header><svg viewBox="0 0 96 96" fill="#f5f5f5" width="54" height="54">${cardMark}</svg>cogore</header>
    <h1></h1><div><img src="data:image/png;base64,${picture}" alt=""></div></html>`);
    await card.evaluate(async (text) => {
      const heading = document.querySelector("h1");
      heading.textContent = text;
      await document.fonts.ready;
      await document.images[0].decode();
      for (let size = 72; size > 40 && heading.scrollWidth > 500; size -= 2)
        heading.style.fontSize = `${size}px`;
    }, title);
    const raw = await card.screenshot({ scale: "css" });
    const png = await sharp(raw)
      .png({ palette: true, colours: 64, dither: 0, compressionLevel: 9 })
      .toBuffer();
    if (png.length > 80_000) throw new Error(`${id} has ${png.length} bytes. Reduce the detail.`);
    writeFileSync(join(output, `${id}.png`), png);
    record[id] = { alt: title, sha256: createHash("sha256").update(png).digest("hex") };
  } finally {
    await context.close();
  }
}
try {
  const queue = [...selected];
  await Promise.all(
    Array.from({ length: 5 }, async () => {
      for (let card = queue.shift(); card; card = queue.shift()) await draw(card);
    }),
  );
} finally {
  await browser.close();
}
writeFileSync(
  manifest,
  `${JSON.stringify(Object.fromEntries(cards.filter(({ id }) => record[id]).map(({ id }) => [id, record[id]])), null, 2)}\n`,
);
console.log(`Drew ${selected.length} link previews.`);
