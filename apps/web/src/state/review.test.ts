import { describe, expect, it } from "vitest";
import { conceptMemory, dueReview, mastery } from "./review";

const day = 86_400_000;

describe("local review", () => {
  it("grows stability only with passes made after the concept was due", () => {
    expect(conceptMemory([0]).stability).toBe(3 * day);
    expect(conceptMemory([0, 4 * day]).stability).toBe(7.5 * day);
    expect(conceptMemory([0, 4 * day, 12 * day]).stability).toBe(18.75 * day);
    // A second pass on the same day is not a review.
    expect(conceptMemory([0, day]).stability).toBe(3 * day);
    expect(conceptMemory(Array.from({ length: 12 }, (_, i) => i * 400 * day)).stability).toBe(
      180 * day,
    );
    expect(mastery(3 * day, 3 * day)).toBe(0.5);
  });

  it("picks the most faded due concept and its first level", () => {
    const levels = [
      { id: "a", concepts: ["cache"] },
      { id: "b", concepts: ["queue", "cache"] },
      { id: "c", concepts: ["quorum reads"] },
    ];
    const passed: Record<string, number> = { a: 0, b: 5 * day, c: 9 * day };
    const item = dueReview(levels, (id) => passed[id] ?? null, null, 12.5 * day);
    // cache: S grew to 7.5 days and is not due yet. queue (S 3) faded more than quorum reads.
    expect(item).toMatchObject({ concept: "queue", levelId: "b" });
    expect(dueReview(levels, (id) => passed[id] ?? null, null, 7.9 * day)).toBeNull();
  });

  it("leaves out the concepts of the next level", () => {
    const levels = [
      { id: "a", concepts: ["cache"] },
      { id: "b", concepts: ["cache"] },
    ];
    expect(dueReview(levels, (id) => (id === "a" ? 0 : null), "b", 30 * day)).toBeNull();
    expect(dueReview(levels, (id) => (id === "a" ? 0 : null), null, 30 * day)).toMatchObject({
      concept: "cache",
      levelId: "a",
    });
  });
});
