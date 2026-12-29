// Local card decoding proof. It uses no app server, account, provider, or upload.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import path from "node:path";
import { promisify } from "node:util";
import { chromium, devices, firefox, webkit } from "@playwright/test";

const folder = path.resolve(".local/card-browser-proof");
await mkdir(folder, { recursive: true });
await promisify(execFile)("cargo", [
  ...(process.env.COGORE_TEST_TOOLCHAIN ? [`+${process.env.COGORE_TEST_TOOLCHAIN}`] : []),
  "run",
  "--locked",
  "-p",
  "cogore-render",
  "--bin",
  "card-proof",
  "--",
  folder,
]);
const cards = JSON.parse(await readFile(path.join(folder, "proof.json"), "utf8"));
const files = new Map();
for (const card of cards) {
  for (const format of card.webpSha256 ? ["png", "webp", "svg"] : ["png", "svg"]) {
    const file = `${card.name}.${format}`;
    files.set(`/${file}`, {
      bytes: await readFile(path.join(folder, file)),
      type: format === "svg" ? "image/svg+xml" : `image/${format}`,
    });
  }
}
const server = createServer((request, response) => {
  const file = files.get(request.url);
  if (file) {
    response.writeHead(200, { "content-type": file.type });
    response.end(file.bytes);
  } else if (request.url === "/") {
    response.writeHead(200, { "content-type": "text/html" });
    response.end("<!doctype html><title>Card decoding proof</title>");
  } else {
    response.writeHead(404);
    response.end();
  }
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
const evidence = [];
try {
  for (const [profile, engine, options] of [
    ["desktop-chromium", chromium, devices["Desktop Chrome"]],
    ["mobile-chromium", chromium, devices["Pixel 7"]],
    ["mobile-webkit", webkit, devices["iPhone 15"]],
    ["desktop-firefox", firefox, devices["Desktop Firefox"]],
  ]) {
    const browser = await engine.launch();
    try {
      const context = await browser.newContext(options);
      const remote = [];
      await context.route("**/*", (route) => {
        if (new URL(route.request().url()).origin !== origin) {
          remote.push(route.request().url());
          return route.abort();
        }
        return route.continue();
      });
      const page = await context.newPage();
      await page.goto(origin);
      const results = await page.evaluate(async (inputs) => {
        const read = async (name, format, size) => {
          const image = new Image();
          image.src = `/${name}.${format}`;
          await image.decode();
          if (image.naturalWidth !== size[0] || image.naturalHeight !== size[1])
            throw new Error("Incorrect card dimensions");
          const canvas = document.createElement("canvas");
          [canvas.width, canvas.height] = size;
          const context = canvas.getContext("2d");
          context.drawImage(image, 0, 0);
          return context.getImageData(0, 0, ...size).data;
        };
        const output = [];
        for (const { name, size, webpSha256 } of inputs) {
          const png = await read(name, "png", size);
          const webp = webpSha256 ? await read(name, "webp", size) : null;
          const svg = await read(name, "svg", size);
          let webpChanged = 0;
          let svgChanged = 0;
          for (let i = 0; i < png.length; i += 4) {
            if (webp && (
              png[i] !== webp[i] ||
              png[i + 1] !== webp[i + 1] ||
              png[i + 2] !== webp[i + 2] ||
              png[i + 3] !== webp[i + 3]
            ))
              webpChanged++;
            if (
              Math.abs(png[i] - svg[i]) > 16 ||
              Math.abs(png[i + 1] - svg[i + 1]) > 16 ||
              Math.abs(png[i + 2] - svg[i + 2]) > 16 ||
              Math.abs(png[i + 3] - svg[i + 3]) > 16
            )
              svgChanged++;
          }
          output.push({ name, size, webpCompared: !!webp, webpChanged, svgRatio: svgChanged / (size[0] * size[1]) });
        }
        return output;
      }, cards);
      assert.deepEqual(remote, [], "Card drawing must have no remote resource requests");
      for (const result of results) {
        assert.equal(
          result.webpChanged,
          0,
          `${profile}/${result.name}: lossless WebP differs from PNG`,
        );
        assert.ok(
          result.svgRatio <= 0.02,
          `${profile}/${result.name}: SVG differs by ${result.svgRatio}`,
        );
      }
      evidence.push({ profile, pass: true, results });
      console.log(`${profile}: eight square/OG cards and two profile PNG/SVG cards pass.`);
    } finally {
      await browser.close();
    }
  }
  await writeFile(path.join(folder, "browser.json"), JSON.stringify(evidence, null, 2));
} finally {
  await new Promise((resolve) => server.close(resolve));
}
