import { readStudy } from "@cogore/study/node";
import { describe, expect, it } from "vitest";
import { highlight, tokens } from "./highlight";

const kinds = (text: string, lang: Parameters<typeof tokens>[1] = "python") =>
  tokens(text, lang)
    .filter(({ kind }) => kind)
    .map(({ kind, text: part }) => `${kind}:${part}`);

describe("the code of a lesson", () => {
  it("names comments, strings, words of the language and numbers", () => {
    expect(kinds("def mean(xs):  # one pass\n    return sum(xs) / 1_000.5e-3")).toEqual([
      "word:def",
      "name:mean",
      "note:# one pass",
      "word:return",
      "number:1_000.5e-3",
    ]);
  });
  it("keeps a sign inside a string out of the comments", () => {
    expect(kinds("x = f'# {y}' + \"it's\"")).toEqual(["text:f'# {y}'", 'text:"it\'s"']);
    expect(kinds('"""a\n# b"""')).toEqual(['text:"""a\n# b"""']);
  });
  it("leaves digits in a name alone", () => {
    expect(kinds("w2 = layer_10.t5")).toEqual([]);
  });
  it("reads SQL, C++ and shell", () => {
    expect(kinds("select a from b -- all", "sql")).toEqual([
      "word:select",
      "word:from",
      "note:-- all",
    ]);
    expect(kinds("#include <a.h>\nint x = 3; // n", "cpp")).toEqual([
      "word:#include",
      "text:<a.h>",
      "word:int",
      "number:3",
      "note:// n",
    ]);
    expect(kinds('test $# -gt 0 # none\necho "$1"', "bash")).toEqual([
      "number:0",
      "note:# none",
      "word:echo",
      'text:"$1"',
    ]);
  });
  it("leaves plain text plain", () => {
    expect(tokens("for 3 # x", "text")).toEqual([{ text: "for 3 # x" }]);
    expect(kinds("a: true # on", "yaml")).toEqual(["word:true", "note:# on"]);
  });
  it("changes no character of any lesson", () => {
    const { lessons } = readStudy();
    const codes = lessons.flatMap(({ sections, exercise }) =>
      [...sections, exercise].flatMap(({ code }) => code ?? []),
    );
    expect(codes.length).toBeGreaterThan(0);
    for (const { text, lang } of codes) {
      const parts = tokens(text, lang);
      expect(parts.map((part) => part.text).join("")).toBe(text);
      const plain = highlight(text, lang)
        .replace(/<[^>]+>/gu, "")
        .replaceAll("&lt;", "<")
        .replaceAll("&gt;", ">")
        .replaceAll("&amp;", "&");
      expect(plain).toBe(text);
    }
  });
});
