/**
 * The sounds of the site. Everything is made in the browser from a few sine partials, so there
 * is no audio file to load. All notes come from one pentatonic scale, so sounds that overlap
 * still fit together. A sound only answers something that the learner did: never a page load,
 * a hover, or a timer.
 */
export type SoundName =
  | "tap"
  | "pick"
  | "right"
  | "wrong"
  | "finish"
  | "perfect"
  | "level"
  | "streak"
  | "chest"
  | "count"
  | "land"
  | "connect"
  | "cut"
  | "run"
  | "hot"
  | "pass";

interface Note {
  /** Seconds after the start of the sound. */
  at?: number;
  /** Steps on the scale from D4. */
  step: number;
  /** Seconds until the note is silent. */
  length?: number;
  gain?: number;
  /** `mallet`: soft, for answers. `glass`: bright, for rewards. `wood`: dry, for controls. */
  voice?: "mallet" | "glass" | "wood";
}

/** D major pentatonic, in Hz, from D4. Steps below 0 and above 4 change the octave. */
const scale = [293.66, 329.63, 369.99, 440, 493.88];
export function pitch(step: number): number {
  const octave = Math.floor(step / scale.length);
  return (scale[step - octave * scale.length] ?? 293.66) * 2 ** octave;
}

const climb = (from: number, count: number, gap: number, voice: Note["voice"]): Note[] =>
  Array.from({ length: count }, (_, index) => ({
    at: index * gap,
    step: from + index,
    voice,
    length: 0.5 + index * 0.06,
  }));

/** `combo` is the count of right answers in a row: each one starts a step higher, up to 8. */
export function notes(name: SoundName, combo = 1): Note[] {
  switch (name) {
    case "tap":
      return [{ step: 5, length: 0.05, gain: 0.35, voice: "wood" }];
    case "pick":
      return [{ step: 7, length: 0.09, gain: 0.45, voice: "wood" }];
    case "right": {
      const start = 4 + Math.min(8, Math.max(1, combo)) - 1;
      return [
        { step: start, length: 0.28 },
        { at: 0.085, step: start + 2, length: 0.5 },
      ];
    }
    // Low, short and soft: a mistake is information, not an alarm.
    case "wrong":
      return [
        { step: 1, length: 0.18, gain: 0.7 },
        { at: 0.11, step: -1, length: 0.32, gain: 0.6 },
      ];
    case "finish":
      return climb(3, 4, 0.09, "mallet");
    case "perfect":
      return [
        ...climb(3, 5, 0.075, "mallet"),
        { at: 0.42, step: 10, length: 1.1, gain: 0.7, voice: "glass" },
        { at: 0.42, step: 13, length: 1.3, gain: 0.5, voice: "glass" },
      ];
    case "level":
      return [
        { step: 0, length: 0.9, gain: 0.8 },
        { at: 0.12, step: 3, length: 0.9 },
        { at: 0.24, step: 5, length: 1, voice: "glass" },
        { at: 0.36, step: 10, length: 1.4, gain: 0.8, voice: "glass" },
      ];
    case "streak":
      return [
        { step: 5, length: 0.3, voice: "glass" },
        { at: 0.1, step: 8, length: 0.35, voice: "glass" },
        { at: 0.2, step: 12, length: 1, voice: "glass" },
      ];
    case "chest":
      return [
        { step: -5, length: 0.12, gain: 0.8, voice: "wood" },
        ...climb(5, 6, 0.055, "glass").map((note) => ({ ...note, at: (note.at ?? 0) + 0.14 })),
      ];
    case "count":
      return [{ step: 9, length: 0.04, gain: 0.22, voice: "wood" }];
    case "land":
      return [
        { step: -5, length: 0.09, gain: 0.8, voice: "wood" },
        { at: 0.015, step: 0, length: 0.14, gain: 0.35 },
      ];
    case "connect":
      return [
        { step: 3, length: 0.12, gain: 0.5 },
        { at: 0.05, step: 5, length: 0.2, gain: 0.5 },
      ];
    case "cut":
      return [{ step: -3, length: 0.08, gain: 0.7, voice: "wood" }];
    case "run":
      return [
        { step: 0, length: 0.3, gain: 0.5 },
        { at: 0.07, step: 2, length: 0.4, gain: 0.5 },
      ];
    case "hot":
      return [
        { step: 0, length: 0.22, gain: 0.55 },
        { at: 0.16, step: 0, length: 0.3, gain: 0.45 },
      ];
    case "pass":
      return [...climb(5, 3, 0.1, "mallet"), { at: 0.3, step: 10, length: 1.2, voice: "glass" }];
  }
}

/** Partials as [ratio, gain, share of the length]. */
const voices: Record<NonNullable<Note["voice"]>, readonly (readonly [number, number, number])[]> = {
  mallet: [
    [1, 1, 1],
    [2, 0.18, 0.5],
    [3.98, 0.1, 0.18],
  ],
  glass: [
    [1, 0.7, 1],
    [2.76, 0.16, 0.45],
    [5.4, 0.05, 0.2],
  ],
  wood: [
    [1, 0.9, 1],
    [2.42, 0.4, 0.4],
  ],
};
const loudness = 0.16;
/** Two sounds of one kind closer than this are one sound. */
const minGap = 35;

const storageKey = "cogore:sound";
let context: AudioContext | undefined;
let output: AudioNode | undefined;
const last = new Map<SoundName, number>();

/** The choice stays on this device: a phone at work and a laptop at home can differ. */
export function soundOn(): boolean {
  try {
    return localStorage.getItem(storageKey) !== "off";
  } catch {
    return false;
  }
}
export function setSoundOn(on: boolean) {
  try {
    if (on) localStorage.removeItem(storageKey);
    else localStorage.setItem(storageKey, "off");
  } catch {
    // Without storage the site stays silent.
  }
  if (!on) void context?.suspend().catch(() => {});
  document.dispatchEvent(new CustomEvent("cogore:sound", { detail: on }));
}

function open(): AudioContext | undefined {
  if (context) return context;
  const Context = globalThis.AudioContext;
  if (!Context) return undefined;
  context = new Context({ latencyHint: "interactive" });
  // A limiter: many sounds at once never get louder than one clear sound.
  const limit = context.createDynamicsCompressor();
  limit.threshold.value = -18;
  limit.ratio.value = 8;
  limit.attack.value = 0.002;
  limit.connect(context.destination);
  output = limit;
  return context;
}

/** Plays a sound now. Call it in the handler of the learner's own act. */
export function sound(name: SoundName, options: { combo?: number } = {}): boolean {
  if (typeof document === "undefined" || document.hidden || !soundOn()) return false;
  const now = performance.now();
  if (now - (last.get(name) ?? Number.NEGATIVE_INFINITY) < minGap) return false;
  try {
    const audio = open();
    if (!audio || !output) return false;
    last.set(name, now);
    if (audio.state === "suspended") void audio.resume().catch(() => {});
    const start = audio.currentTime + 0.005;
    for (const note of notes(name, options.combo)) {
      const at = start + (note.at ?? 0);
      const length = note.length ?? 0.3;
      for (const [ratio, gain, share] of voices[note.voice ?? "mallet"]) {
        const tone = audio.createOscillator();
        const envelope = audio.createGain();
        const end = at + Math.max(0.03, length * share);
        tone.frequency.value = pitch(note.step) * ratio;
        envelope.gain.setValueAtTime(0, at);
        envelope.gain.linearRampToValueAtTime(loudness * gain * (note.gain ?? 1), at + 0.004);
        envelope.gain.exponentialRampToValueAtTime(0.0001, end);
        tone.connect(envelope).connect(output);
        tone.start(at);
        tone.stop(end + 0.02);
      }
    }
    return true;
  } catch {
    // A browser with no free audio device must not break the exercise.
    return false;
  }
}
