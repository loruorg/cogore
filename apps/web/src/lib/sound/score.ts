import type { Note, Score } from "./synth";

/**
 * What each sound plays. All notes come from one pentatonic scale, so sounds that overlap still
 * fit together. `level` is the loudness on a small speaker in dB: controls are quiet, answers are
 * clear, rewards are the loudest.
 */
export const soundNames = [
  // Controls
  "tap",
  "press",
  "pick",
  "step",
  "on",
  "off",
  "open",
  "close",
  "flip",
  "undo",
  "copy",
  "deny",
  "count",
  "tick",
  // The board
  "lift",
  "land",
  "connect",
  "cut",
  "run",
  "flow",
  "hot",
  "pass",
  // Answers and rewards
  "right",
  "near",
  "wrong",
  "done",
  "finish",
  "perfect",
  "level",
  "streak",
  "chest",
  // Other people and the microphone
  "match",
  "go",
  "win",
  "lose",
  "join",
  "leave",
  "message",
  "record",
  "stop",
] as const;
export type SoundName = (typeof soundNames)[number];

export interface SoundOptions {
  /** `right`: the count of right answers in a row. Each one starts a step higher, up to 8. */
  combo?: number;
  /** `pass`: how many stars light up, one note for each. */
  stars?: number;
  /** `step`: the place on the slider, 0 to 1. `flow`: the load of the hottest part, 0 to 1. */
  value?: number;
}

/** A run of notes up the scale. */
const climb = (steps: readonly number[], gap: number, more: Partial<Note> = {}): Note[] =>
  steps.map((step, index) => ({ at: index * gap, step, length: 0.4 + index * 0.05, ...more }));
const chord = (steps: readonly number[], at: number, more: Partial<Note> = {}): Note[] =>
  steps.map((step, index) => ({
    at: at + index * 0.012,
    step,
    length: 1.3,
    pan: steps.length > 1 ? (index / (steps.length - 1) - 0.5) * 0.8 : 0,
    ...more,
  }));
const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

/** Slider positions with their own pitch. */
export const sliderSteps = 12;
/** The states of the traffic sound: calm, busy, full. */
const flow = [
  { voice: "glass", from: 10 },
  { voice: "mallet", from: 5 },
  { voice: "pluck", from: 0 },
] as const;
const pattern = [0, 3, 2, 5, 3, 7, 5, 2];

/** The variant of a sound. Each variant is rendered once and kept. */
export function variant(name: SoundName, options: SoundOptions = {}): number {
  if (name === "right") return clamp(Math.round(options.combo ?? 1), 1, 8);
  if (name === "pass") return clamp(Math.round(options.stars ?? 3), 1, 3);
  if (name === "step") return Math.round(clamp(options.value ?? 0.5, 0, 1) * (sliderSteps - 1));
  if (name === "flow") {
    const load = options.value ?? 0;
    return load >= 0.9 ? 2 : load >= 0.6 ? 1 : 0;
  }
  return 0;
}

/** `beat` picks the note of `flow`, so a run plays a short melody. */
export function score(name: SoundName, kind = variant(name), beat = 0): Score {
  switch (name) {
    case "tap":
      return { level: -28, notes: [{ step: 8, length: 0.05, voice: "wood" }] };
    case "press":
      return {
        level: -26,
        notes: [
          { step: 5, length: 0.07, voice: "wood" },
          { step: 5, length: 0.14, gain: 0.5 },
        ],
      };
    case "pick":
      return {
        level: -27,
        notes: [
          { step: 10, length: 0.05, voice: "wood" },
          { step: 10, length: 0.12, gain: 0.45 },
        ],
      };
    case "step":
      return { level: -32, notes: [{ step: 3 + kind, length: 0.04, voice: "wood" }] };
    case "on":
      return {
        level: -26,
        notes: [
          { step: 5, length: 0.06, voice: "wood" },
          { at: 0.055, step: 8, length: 0.16 },
        ],
      };
    case "off":
      return {
        level: -27,
        notes: [
          { step: 8, length: 0.06, voice: "wood" },
          { at: 0.055, step: 5, length: 0.14 },
        ],
      };
    case "open":
      return {
        level: -30,
        notes: [
          { step: 5, to: 13, length: 0.17, voice: "air" },
          { at: 0.06, step: 7, length: 0.2, gain: 0.35 },
        ],
      };
    case "close":
      return {
        level: -31,
        notes: [
          { step: 12, to: 4, length: 0.15, voice: "air" },
          { at: 0.05, step: 4, length: 0.16, gain: 0.3 },
        ],
      };
    // A card turns over and lands on the table.
    case "flip":
      return {
        level: -25,
        notes: [
          { step: 6, to: 15, length: 0.13, voice: "air" },
          { at: 0.1, step: 4, length: 0.07, voice: "wood", gain: 0.9 },
        ],
      };
    case "undo":
      return {
        level: -26,
        notes: [
          { step: 13, to: 5, length: 0.14, voice: "air", gain: 0.7 },
          { at: 0.04, step: 7, length: 0.12 },
          { at: 0.11, step: 5, length: 0.2 },
        ],
      };
    case "copy":
      return {
        level: -24,
        room: 0.1,
        notes: [
          { step: 7, length: 0.05, voice: "wood" },
          { at: 0.07, step: 12, length: 0.35, voice: "glass", gain: 0.7 },
        ],
      };
    case "deny":
      return {
        level: -27,
        notes: [
          { step: 0, length: 0.08, voice: "pluck" },
          { at: 0.09, step: 0, length: 0.12, voice: "pluck", gain: 0.8 },
        ],
      };
    case "count":
      return { level: -31, notes: [{ step: 11, length: 0.035, voice: "wood" }] };
    case "tick":
      return { level: -27, notes: [{ step: 6, length: 0.05, voice: "wood" }] };

    case "lift":
      return {
        level: -28,
        notes: [
          { step: 7, length: 0.05, voice: "wood" },
          { at: 0.02, step: 8, to: 13, length: 0.09, voice: "air", gain: 0.6 },
        ],
      };
    case "land":
      return {
        level: -21,
        notes: [
          { step: -4, length: 0.16, voice: "thud" },
          { step: 5, length: 0.05, voice: "wood", gain: 0.5 },
        ],
      };
    case "connect":
      return {
        level: -21,
        room: 0.06,
        notes: [
          { step: 8, length: 0.04, voice: "wood", gain: 0.7 },
          { step: 3, length: 0.14, voice: "pluck", gain: 0.8 },
          { at: 0.055, step: 7, length: 0.28, voice: "pluck" },
        ],
      };
    case "cut":
      return {
        level: -23,
        notes: [
          { step: 12, length: 0.025, voice: "wood" },
          { at: 0.045, step: 9, length: 0.04, voice: "wood" },
          { at: 0.05, step: 0, length: 0.16, voice: "pluck", gain: 0.6 },
        ],
      };
    case "run":
      return {
        level: -20,
        room: 0.08,
        notes: [
          { step: 2, to: 14, length: 0.34, voice: "air", gain: 0.45 },
          ...climb([0, 3, 5, 8], 0.06, { voice: "pluck", length: 0.26 }),
        ],
      };
    // The traffic of a live run: higher and lighter while the parts are calm.
    case "flow": {
      const state = flow[kind] ?? flow[0];
      return {
        level: kind === 2 ? -31 : -35,
        room: 0.12,
        notes: [
          {
            step: state.from + (pattern[beat % pattern.length] ?? 0),
            length: 0.22,
            voice: state.voice,
            pan: beat % 2 ? 0.4 : -0.4,
          },
        ],
      };
    }
    // Three low pulses. A mistake is information, not an alarm.
    case "hot":
      return {
        level: -20,
        notes: [0, 1, 2].map((index) => ({
          at: index * 0.13,
          step: index === 1 ? 1 : 0,
          length: 0.16,
          voice: "pluck",
          gain: 1 - index * 0.15,
        })),
      };
    // The star notes start with the star animation of the report.
    case "pass": {
      const stars = [8, 10, 12].slice(0, kind);
      const last = 0.4 + (kind - 1) * 0.12;
      return {
        level: -15,
        room: 0.2,
        notes: [
          ...climb([3, 5, 7], 0.085, { length: 0.35 }),
          ...stars.flatMap((step, index): Note[] => [
            { at: 0.4 + index * 0.12, step, length: 0.7, voice: "glass", pan: index * 0.4 - 0.4 },
            { at: 0.4 + index * 0.12, step: step - 5, length: 0.4, gain: 0.7 },
          ]),
          ...(kind === 3 ? chord([5, 8, 15], last + 0.13, { voice: "glass", gain: 0.6 }) : []),
        ],
      };
    }

    case "right": {
      const start = 4 + kind;
      return {
        level: -17,
        room: 0.12,
        notes: [
          { step: start, length: 0.26 },
          { at: 0.09, step: start + 3, length: 0.55 },
          { at: 0.09, step: start + 3, length: 0.6, voice: "glass", gain: 0.35 },
        ],
      };
    }
    case "near":
      return {
        level: -20,
        room: 0.06,
        notes: [
          { step: 5, length: 0.2 },
          { at: 0.12, step: 4, length: 0.35 },
        ],
      };
    case "wrong":
      return {
        level: -20,
        notes: [
          { step: 1, length: 0.18, voice: "pluck" },
          { at: 0.12, step: -1, length: 0.36, voice: "pluck" },
          { at: 0.12, step: -1, length: 0.2, voice: "thud", gain: 0.5 },
        ],
      };
    case "done":
      return {
        level: -18,
        room: 0.15,
        notes: [
          { step: 5, length: 0.24 },
          { at: 0.08, step: 8, length: 0.4 },
          { at: 0.16, step: 10, length: 0.8, voice: "glass", gain: 0.6 },
        ],
      };
    case "finish":
      return {
        level: -16,
        room: 0.2,
        notes: [
          ...climb([3, 5, 7], 0.1, { voice: "pluck", gain: 0.7 }),
          ...climb([3, 5, 7], 0.1),
          ...chord([5, 8, 10], 0.32),
          ...chord([10, 13], 0.32, { voice: "glass", gain: 0.45 }),
        ],
      };
    case "perfect":
      return {
        level: -15,
        room: 0.24,
        notes: [
          ...climb([3, 5, 7, 8, 10], 0.08),
          ...climb([3, 5, 7, 8, 10], 0.08, { voice: "pluck", gain: 0.5 }),
          ...chord([0, 5, 8, 10], 0.44, { length: 1.5 }),
          ...climb([12, 13, 15, 17], 0.07, { voice: "glass", length: 0.9, gain: 0.45 }).map(
            (note) => ({ ...note, at: (note.at ?? 0) + 0.5 }),
          ),
        ],
      };
    case "level":
      return {
        level: -15,
        room: 0.26,
        notes: [
          { step: 0, to: 16, length: 0.55, voice: "air", gain: 0.4 },
          ...climb([0, 3, 5, 8, 10], 0.1, { voice: "pluck" }),
          ...chord([0, 3, 5, 8], 0.55, { voice: "pluck", length: 1.2, gain: 0.8 }),
          ...chord([10, 13, 15], 0.55, { voice: "glass", length: 1.7, gain: 0.5 }),
        ],
      };
    case "streak":
      return {
        level: -16,
        room: 0.2,
        notes: [
          { step: 3, to: 15, length: 0.28, voice: "air", gain: 0.6 },
          { at: 0.12, step: 5, length: 0.3 },
          { at: 0.22, step: 8, length: 0.35 },
          { at: 0.32, step: 12, length: 1, voice: "glass" },
          { at: 0.32, step: 7, length: 0.7, gain: 0.7 },
        ],
      };
    // The lock clicks twice, then the light comes out.
    case "chest":
      return {
        level: -16,
        room: 0.24,
        notes: [
          { step: 0, length: 0.08, voice: "wood" },
          { at: 0.12, step: -3, length: 0.14, voice: "thud" },
          { at: 0.12, step: 3, length: 0.06, voice: "wood", gain: 0.7 },
          ...climb([5, 7, 8, 10, 12, 13, 15], 0.055, { voice: "glass", gain: 0.6 }).map((note) => ({
            ...note,
            at: (note.at ?? 0) + 0.24,
          })),
          ...chord([5, 8, 12], 0.62),
        ],
      };

    case "match":
      return {
        level: -15,
        room: 0.16,
        notes: [0, 0.34].flatMap((at): Note[] => [
          { at, step: 5, length: 0.2, voice: "pluck" },
          { at: at + 0.1, step: 10, length: 0.45, voice: "pluck" },
          { at: at + 0.1, step: 10, length: 0.6, voice: "glass", gain: 0.5 },
        ]),
      };
    case "go":
      return {
        level: -16,
        room: 0.18,
        notes: [
          ...chord([5, 8, 10], 0, { length: 0.7, voice: "pluck" }),
          { step: 15, length: 0.9, voice: "glass", gain: 0.5 },
        ],
      };
    case "win":
      return {
        level: -15,
        room: 0.24,
        notes: [
          { step: 5, length: 0.16, voice: "pluck" },
          { at: 0.11, step: 5, length: 0.16, voice: "pluck" },
          { at: 0.22, step: 8, length: 0.3, voice: "pluck" },
          ...chord([5, 8, 10], 0.42, { voice: "pluck", length: 1.1 }),
          ...climb([10, 12, 13, 15], 0.08, { voice: "glass", length: 0.9, gain: 0.5 }).map(
            (note) => ({ ...note, at: (note.at ?? 0) + 0.46 }),
          ),
        ],
      };
    case "lose":
      return {
        level: -19,
        room: 0.18,
        notes: [
          { step: 7, length: 0.3 },
          { at: 0.16, step: 5, length: 0.35 },
          { at: 0.32, step: 3, length: 0.8 },
          { at: 0.32, step: 0, length: 0.9, gain: 0.7 },
        ],
      };
    case "join":
      return {
        level: -22,
        room: 0.12,
        notes: [
          { step: 5, length: 0.2 },
          { at: 0.1, step: 8, length: 0.45 },
        ],
      };
    case "leave":
      return {
        level: -24,
        room: 0.12,
        notes: [
          { step: 8, length: 0.2 },
          { at: 0.1, step: 5, length: 0.4 },
        ],
      };
    case "message":
      return {
        level: -23,
        room: 0.1,
        notes: [
          { step: 10, length: 0.12 },
          { at: 0.07, step: 12, length: 0.3 },
        ],
      };
    case "record":
      return {
        level: -20,
        notes: [
          { step: 7, length: 0.12 },
          { at: 0.1, step: 10, length: 0.22 },
        ],
      };
    case "stop":
      return {
        level: -21,
        notes: [
          { step: 10, length: 0.12 },
          { at: 0.1, step: 7, length: 0.22 },
        ],
      };
  }
}
