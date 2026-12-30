/**
 * Plays the sounds of the site. The browser makes each one from notes (`sound/score.ts`), so
 * there is no audio file to load. A sound only answers something that the learner did or waits
 * for: never a page load, a hover, or a timer.
 */
import { type SoundName, type SoundOptions, score, variant } from "./sound/score";
import { render } from "./sound/synth";

export type { SoundName } from "./sound/score";
export interface PlayOptions extends SoundOptions {
  /** Seconds to wait, to meet a motion on the screen. */
  delay?: number;
  /** Play in a tab that is not in front: only for something that the learner waits for. */
  background?: boolean;
}

/** Two sounds of one kind closer than this are one sound. */
const minGap = 35;
/** One celebration waits for the one before it. */
const rewards = new Set<SoundName>([
  "done",
  "finish",
  "perfect",
  "pass",
  "level",
  "streak",
  "chest",
]);
/** Made in idle time after the first sound, so that a result never waits for its sound. */
const early: readonly [SoundName, SoundOptions?][] = [
  ["right"],
  ["right", { combo: 2 }],
  ["right", { combo: 3 }],
  ["wrong"],
  ["pass"],
  ["finish"],
  ["perfect"],
  ["streak"],
];
/** Seconds that a celebration can wait. A later one is dropped, because the learner moved on. */
const longestWait = 2.5;
/** A browser that starts its audio later than this has missed the act. */
const patience = 400;
/** Seconds without a sound before the audio device can sleep. */
const rest = 20;

const storageKey = "cogore:sound";
let context: AudioContext | undefined;
let output: AudioNode | undefined;
let sleep: ReturnType<typeof setTimeout> | undefined;
let soundedAt = Number.NEGATIVE_INFINITY;
/** The audio time when the present celebration has said the most of it. */
let rewardEnd = 0;
let beat = 0;
const last = new Map<SoundName, number>();
const made = new Map<string, AudioBuffer>();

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
/** When the last sound started, on the clock of `performance.now()`. */
export const lastSound = () => soundedAt;

function open(): AudioContext | undefined {
  if (context && context.state !== "closed") return context;
  const Context = globalThis.AudioContext;
  if (!Context) return undefined;
  context = new Context({ latencyHint: "interactive" });
  made.clear();
  // Many sounds at once bend softly at the top and never crack.
  const limit = context.createWaveShaper();
  limit.curve = Float32Array.from({ length: 1025 }, (_, index) => {
    const value = index / 512 - 1;
    const over = Math.abs(value) - 0.7;
    return over > 0 ? Math.sign(value) * (0.7 + 0.28 * Math.tanh(over / 0.28)) : value;
  });
  limit.connect(context.destination);
  output = limit;
  return context;
}

/** Starts the audio device at the press, so that the sound of the click is on time. */
export function wakeSound() {
  if (!soundOn()) return;
  try {
    const audio = open();
    // Safari also has the state "interrupted", after a call or another app.
    if (audio && audio.state !== "running") void audio.resume().catch(() => {});
    if (audio) restLater(audio);
  } catch {
    // A browser with no free audio device must not break the page.
  }
}
function restLater(audio: AudioContext) {
  clearTimeout(sleep);
  sleep = setTimeout(() => void audio.suspend().catch(() => {}), rest * 1000);
}

function bufferOf(audio: AudioContext, name: SoundName, options: SoundOptions): AudioBuffer {
  const kind = variant(name, options);
  const part = name === "flow" ? beat++ % 8 : 0;
  const key = `${name}:${kind}:${part}`;
  const kept = made.get(key);
  if (kept) return kept;
  const { left, right } = render(score(name, kind, part), audio.sampleRate);
  const buffer = audio.createBuffer(2, left.length, audio.sampleRate);
  buffer.copyToChannel(left, 0);
  buffer.copyToChannel(right, 1);
  if (!made.size) prepare(audio);
  made.set(key, buffer);
  return buffer;
}
function prepare(audio: AudioContext) {
  const idle = globalThis.requestIdleCallback as typeof requestIdleCallback | undefined;
  if (!idle) return;
  const queue = [...early];
  const next = () => {
    const item = queue.shift();
    if (!item || audio !== context) return;
    bufferOf(audio, item[0], item[1] ?? {});
    idle(next);
  };
  idle(next);
}

/** Plays a sound now. Call it in the handler of the learner's own act. */
export function sound(name: SoundName, options: PlayOptions = {}): boolean {
  if (typeof document === "undefined" || !soundOn()) return false;
  if (document.hidden && !options.background) return false;
  const now = performance.now();
  if (now - (last.get(name) ?? Number.NEGATIVE_INFINITY) < minGap) return false;
  try {
    const audio = open();
    if (!audio || !output) return false;
    last.set(name, now);
    // The melody of a run plays by itself and is not the answer to a press.
    if (name !== "flow") soundedAt = now;
    const start = () => {
      if (!output) return;
      const source = audio.createBufferSource();
      source.buffer = bufferOf(audio, name, options);
      source.connect(output);
      let at = audio.currentTime + (options.delay ?? 0);
      if (rewards.has(name)) {
        if (rewardEnd - at > longestWait) return;
        at = Math.max(at, rewardEnd);
        rewardEnd = at + source.buffer.duration * 0.55;
      }
      source.start(at);
      restLater(audio);
    };
    if (audio.state === "running") start();
    else
      void audio
        .resume()
        .then(() => {
          if (performance.now() - now < patience) start();
        })
        .catch(() => {});
    return true;
  } catch {
    // A browser with no free audio device must not break the exercise.
    return false;
  }
}
