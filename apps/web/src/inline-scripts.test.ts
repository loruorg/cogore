import { expect, it } from "vitest";
import { inlineScripts } from "../inline-scripts.mjs";

it("finds each inline script that runs, as a browser reads it", () => {
  const { scripts, handler } = inlineScripts(
    `<script>a()</script><script type="module">b()</script\n><script src="/c.js"></script>` +
      `<script type="application/json">{"d":1}</script><SCRIPT>e()</SCRIPT x><p>text</p><script>f()</script>`,
  );
  expect(scripts).toEqual(["a()", "b()", "e()", "f()"]);
  expect(handler).toBe(false);
});

it("finds inline event handlers outside the script text only", () => {
  for (const html of [
    `<p onclick="a()">text</p>`,
    `<script>a()</script x><img src="/a.png" onerror="b()"><script>c()</script>`,
    `<script src="/a.js" onload="b()"></script>`,
  ])
    expect(inlineScripts(html).handler, html).toBe(true);
  for (const html of [
    `<script>const text = '<p onclick="a()">';</script><p>text</p>`,
    `<i<script>a()</script> title="a" onclick="b()">`,
  ])
    expect(inlineScripts(html).handler, html).toBe(false);
});
