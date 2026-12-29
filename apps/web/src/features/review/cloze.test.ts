import { expect, it } from "vitest";
import { cardTexts } from "./cloze";

const cloze = (front: string, note?: string) =>
  cardTexts("l", { id: "c", kind: "cloze", front, ...(note ? { note } : {}) });

it("asks one hidden part at a time", () => {
  const cards = cloze("Loss starts at {{$\\ln V$}}, about {{11.8}} nats.", "For 128,000 tokens.");
  expect(cards.map((card) => card.key)).toEqual(["lesson:l/c", "lesson:l/c.2"]);
  expect(cards.every((card) => card.note === "l/c")).toBe(true);
  expect(cards[0]?.front).toContain('class="review-gap"');
  expect(cards[0]?.front).toContain("11.8");
  expect(cards[1]?.front).not.toContain("11.8");
  expect(cards[1]?.front).toContain("<math");
  expect(cards[1]?.back).toContain("<mark>11.8</mark>");
  expect(cards[1]?.back).toContain("For 128,000 tokens.");
});
it("hides a part of a formula", () => {
  const [card] = cloze("The rule is $a = {{b^{2}}} + c$.");
  expect(card?.front).toContain("?");
  expect(card?.source).toEqual({
    front: "The rule is $a = ? + c$.",
    back: "The rule is $a = b^{2} + c$.",
  });
  expect(card?.front).not.toContain("{");
  expect(card?.back).toContain("<math");
});
it("keeps a basic card as one card", () => {
  expect(cardTexts("l", { id: "c", kind: "basic", front: "a", back: "**b**" })).toEqual([
    {
      key: "lesson:l/c",
      note: "l/c",
      front: "<p>a</p>",
      back: "<p><strong>b</strong></p>",
      source: { front: "a", back: "**b**" },
    },
  ]);
});
