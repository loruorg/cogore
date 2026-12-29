import { unzipSync, zipSync } from "fflate";
import init from "sql.js";
import { describe, expect, it } from "vitest";
import { fileLimit, type Note, plain } from "./cards.ts";
import { exportPackage } from "./export.ts";
import { importPackage } from "./import.ts";
import { readText, writeText } from "./text.ts";

const note: Note = {
  key: "lesson:one/a",
  deck: ["Topic", "Unit"],
  tags: ["math"],
  front: "What is $n^2$?",
  back: "`n*n`",
  why: "Multiply twice.",
  lesson: "one",
};
const sql = await init();
it("round trips current packages with stable GUIDs", async () => {
  const first = importPackage(sql, await exportPackage(sql, [note]));
  const next = importPackage(sql, await exportPackage(sql, [{ ...note, back: "new" }]));
  expect(first.cards[0]?.guid).toBe(next.cards[0]?.guid);
  expect(first.cards[0]?.front).toBe(note.front);
  expect(next.cards[0]?.back).toContain("new");
});
it("discards scripts, event handlers and remote images", () => {
  expect(
    plain(
      '<b onclick="bad()">Yes</b><script>bad()</script><img src="https://bad" onerror="bad()">',
    ),
  ).toBe("Yes");
});
describe("text", () => {
  for (const format of ["csv", "markdown", "text"] as const)
    it(format, () => {
      const n = { ...note, front: '=a|b, "ok"\nagain', back: "a & b" };
      expect(readText(writeText([n], format), format).cards[0]?.front).toBe(n.front);
    });
  it("uses the selected separators", () => {
    expect(readText("a::b##c::d", "quizlet", { row: "##", field: "::" }).cards).toHaveLength(2);
    expect(writeText([note], "quizlet")).toContain("What is n^2?\tn*n");
  });
  it("recognizes Anki note headers and clozes", () => {
    const result = readText(
      "#separator:tab\n#html:true\n#tags column:3\nThe {{c1::word::hint}}\t<b>test</b>\tone two",
      "anki",
    );
    expect(result.cards[0]).toMatchObject({
      front: "The {{word}}",
      back: "test",
      tags: ["one", "two"],
    });
  });
});

it("rejects broken and oversized archives", () => {
  for (let size = 0; size < 512; size += 5)
    expect(() => importPackage(sql, new Uint8Array(size).fill(size))).toThrow("invalid");
  expect(() => importPackage(sql, new Uint8Array(fileLimit + 1))).toThrow("large");
});

it("refuses truncated databases and excessive Zstandard frames", async () => {
  const pkg = await exportPackage(sql, [note]);
  for (const stop of [8, 64, pkg.length / 2, pkg.length - 10]) {
    expect(() => importPackage(sql, pkg.subarray(0, stop))).toThrow("invalid");
  }
  const files = unzipSync(pkg);
  const frame = files["collection.anki21b"];
  if (!frame) throw new Error("Missing collection");
  frame.fill(255, 5, 9);
  expect(() => importPackage(sql, zipSync(files))).toThrow("large");
});
it("rejects unusable separators, bad quotes and too many text records", () => {
  expect(() => readText("a|b", "quizlet", { field: "|", row: "|" })).toThrow("separators");
  expect(() => readText('"unterminated', "csv")).toThrow("invalid");
  expect(() => readText("a,b\n".repeat(10001), "csv")).toThrow("large");
  expect(readText(`${"x".repeat(3000)},back`, "csv")).toMatchObject({ cards: [], skipped: 1 });
});
it("escapes text before sending fields to Anki", async () => {
  const { render } = await import("./render.ts");
  const { fields } = await render({
    ...note,
    front: '<script>bad()</script><img src=x onerror="bad()">',
    back: "`<b>x</b>`",
  });
  expect(fields.Front).not.toMatch(/<(script|img)/);
  expect(fields.Back).toBe("<code>&lt;b&gt;x&lt;/b&gt;</code>");
});
