import assert from "node:assert/strict";
import test from "node:test";
import {
  expandNoticeModule,
  installPseudoNotice,
  noticeLayoutLocales,
  pseudoNoticeWords,
} from "../tests/e2e/support/notice-locales.mjs";

const messages = {
  "settings.notifications.title": "Notifications",
  "settings.inbox.title": "Your notices",
  "settings.inbox.read": "Read",
  "unrelated.value": "Leave unchanged",
};
test("the locale layout set includes both real catalogs and the test expansion", () => {
  assert.deepEqual(noticeLayoutLocales, ["de", "ru", "en-XA"]);
  const expanded = pseudoNoticeWords(messages);
  assert.ok(expanded["settings.inbox.title"].length > messages["settings.inbox.title"].length);
  assert.equal(expanded["unrelated.value"], undefined);
});
test("pseudo locale changes parsed fixed label values without changing module keys or transport", () => {
  const original = `const words=${JSON.stringify(messages)};export default words;fetch('/v1/me/notices');`;
  const result = expandNoticeModule(original, messages);
  assert.equal(result.changed, 3);
  assert.ok(result.code.includes('"settings.notifications.title"'));
  assert.ok(result.code.includes('"unrelated.value":"Leave unchanged"'));
  assert.ok(result.code.includes("fetch('/v1/me/notices')"));
  assert.ok(
    result.code.includes(JSON.stringify(pseudoNoticeWords(messages)["settings.inbox.read"])),
  );
});
test("modules without the fixed catalog marker stay byte-identical", () => {
  const code = 'fetch("/v1/me/notices");const state="Read";';
  assert.deepEqual(expandNoticeModule(code, messages), { code, changed: 0 });
});

test("the compiled template-literal catalog uses the same checked expansion", () => {
  const code =
    'const words={"settings.notifications.title":`Notifications`,"settings.inbox.read":`Read`};';
  const result = expandNoticeModule(code, messages);
  assert.equal(result.changed, 2);
  assert.ok(
    result.code.includes(JSON.stringify(pseudoNoticeWords(messages)["settings.inbox.read"])),
  );
});

test("pseudo labels own a context asset route and release that same route", async () => {
  let installed, removed;
  const context = {
    route: async (pattern, handler) => {
      installed = { pattern, handler };
    },
    unroute: async (pattern, handler) => {
      removed = { pattern, handler };
    },
  };
  const fixture = await installPseudoNotice({ context: () => context }, messages);
  assert.ok(installed.pattern.test("http://localhost:1234/_astro/words.js"));
  assert.equal(installed.pattern.test("http://localhost:1234/v1/me/notices"), false);
  const response = { text: async () => `export default ${JSON.stringify(messages)}` };
  let fulfilled;
  await installed.handler({
    fetch: async () => response,
    request: () => ({ url: () => "http://localhost:1234/_astro/words.js" }),
    fulfill: async (value) => {
      fulfilled = value;
    },
  });
  assert.equal(fulfilled.response, response);
  assert.ok(
    fulfilled.body.includes(
      JSON.stringify(pseudoNoticeWords(messages)["settings.notifications.title"]),
    ),
  );
  assert.equal(fixture.modules.length, 1);
  await fixture.close();
  assert.deepEqual(removed, installed);
});
