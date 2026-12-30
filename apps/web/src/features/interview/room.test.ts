import { startClock } from "@cogore/study/interview";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { currentLine, readDraft, saveDraft } from "./draft";
import { interviewText } from "./questions";
import { dayScores, scheduleFor, storeDay } from "./schedule";

beforeEach(() => {
  const values = new Map<string, string>();
  const store = {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => values.set(key, value),
    removeItem: (key: string) => values.delete(key),
  };
  vi.stubGlobal("localStorage", store);
  vi.stubGlobal("sessionStorage", store);
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});
it("keeps results in the current day and ignores corrupt data", () => {
  vi.useFakeTimers({ now: new Date(2026, 2, 5, 23, 50) });
  expect(storeDay([0, 0.4, 1])).toBe(true);
  expect(dayScores()).toEqual([0, 0.4, 1]);
  localStorage.setItem("cogore:signed-in", "different-account");
  expect(dayScores()).toEqual([]);
  localStorage.removeItem("cogore:signed-in");
  vi.advanceTimersByTime(11 * 60_000);
  expect(dayScores()).toEqual([]);
  storeDay([2]);
  expect(dayScores()).toEqual([]);
  expect(scheduleFor([])).toEqual([]);
});
it("can resume an old draft and rejects an invalid phase", () => {
  const id = "example";
  const draft = {
    clock: startClock(3, 0),
    asked: [1],
    turns: 0,
    compared: [],
    notes: "hello",
    estimates: [],
    marks: {},
    scoring: false,
  };
  localStorage.setItem("cogore:interview-round:example", JSON.stringify(draft));
  const saved = readDraft(id, 3);
  expect(saved?.notes).toBe("hello");
  expect(saved?.timeline).toEqual([{ id: 0, line: "open", at: 0 }]);
  if (!saved) throw new Error("Missing draft");
  saveDraft(id, { ...saved, clock: { ...saved.clock, phase: 3 } });
  expect(readDraft(id, 3)).toBeNull();
  saveDraft(id, { ...saved, timeline: [{ id: 0, line: "unknown", at: 0 }] });
  expect(readDraft(id, 3)).toBeNull();
});
it("shares the same prompt with the voice script", () => {
  const question = { id: "why-this-level", prompt: "original", followUps: ["why?"] };
  expect(interviewText("how-lab-interviews-work", question).prompt).toContain("decision");
  expect(interviewText("another", question).prompt).toBe("original");
});

it("returns to the last prompt after one or more breaks", () => {
  const timeline = ["open", "ask3", "turn0", "think", "think"].map((line, id) => ({
    line,
    id,
    at: id * 1000,
  }));
  expect(currentLine(timeline, true)).toBe("think");
  expect(currentLine(timeline, false)).toBe("turn0");
  expect(currentLine([], false)).toBe("open");
});
