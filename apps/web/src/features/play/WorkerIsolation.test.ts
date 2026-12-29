import { readFileSync } from "node:fs";
import { locales, type Messages } from "@cogore/i18n";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { WorkerIsolation } from "./WorkerIsolation";

it("shows the worker-pool check and all measured owners in every supported locale", () => {
  for (const locale of locales) {
    const messages = JSON.parse(
      readFileSync(
        new URL(`../../../../../packages/i18n/messages/${locale}.json`, import.meta.url),
        "utf8",
      ),
    ) as Messages;
    const text = messages["sim.limit.workerIsolation"];
    expect(text, locale).toBeTruthy();
    expect(text).not.toMatch(/[{}\r\n]/);
    const html = renderToStaticMarkup(
      createElement(WorkerIsolation, { partIds: ["shared", "batch-workers"], messages }),
    );
    expect(html).toContain(renderToStaticMarkup(createElement("span", null, text)).slice(6, -7));
    expect(html).toContain("<small>shared, batch-workers</small>");
    expect(html).not.toContain("sim.limit.workerIsolation");
  }
});

it("keeps an English check before the locale loads and escapes imported owner IDs", () => {
  const html = renderToStaticMarkup(
    createElement(WorkerIsolation, { partIds: ["<script>bad</script>"] }),
  );
  expect(html).toContain("Traffic classes that need separate worker pools");
  expect(html).toContain("&lt;script&gt;bad&lt;/script&gt;");
  expect(html).not.toContain("<script>");
});
