/**
 * Turns notes into samples. It has no browser parts, so a test can measure each sound.
 *
 * `mallet`: a soft bar, for answers. `glass`: a bell, for rewards. `wood`: a dry click, for
 * controls. `pluck`: a short synthetic string, for the board. `air`: a sweep of noise, for
 * something that moves. `thud`: a weight that lands.
 */
export interface Note {
  /** Seconds after the start of the sound. */
  at?: number;
  /** Steps on the scale from D4. */
  step: number;
  /** `air`: the step where the sweep ends. */
  to?: number;
  /** Seconds until the note is silent. */
  length?: number;
  gain?: number;
  voice?: "mallet" | "glass" | "wood" | "pluck" | "air" | "thud";
  /** -1 left to 1 right. */
  pan?: number;
}
export interface Score {
  notes: readonly Note[];
  /** Loudest 50 ms in dB, as a small speaker plays it. */
  level: number;
  /** The share of the room echo. */
  room?: number;
}

/** D major pentatonic, in Hz, from D4. Steps below 0 and above 4 change the octave. */
const scale = [293.66, 329.63, 369.99, 440, 493.88];
export function pitch(step: number): number {
  const octave = Math.floor(step / scale.length);
  return (scale[step - octave * scale.length] ?? 293.66) * 2 ** octave;
}

/** Partials as [ratio, gain, share of the length]. */
type Partials = readonly (readonly [number, number, number])[];
const mallet: Partials = [
  [1, 1, 1],
  [1.003, 0.4, 0.9],
  [2, 0.24, 0.6],
  [3.98, 0.2, 0.28],
  [9.1, 0.06, 0.08],
];
const glass: Partials = [
  [1, 0.8, 1],
  [2.003, 0.3, 0.8],
  [2.76, 0.18, 0.5],
  [5.4, 0.1, 0.28],
  [8.93, 0.04, 0.12],
];
const wood: Partials = [
  [1, 1, 1],
  [2.42, 0.5, 0.6],
  [4.1, 0.25, 0.35],
];
const thud: Partials = [
  [1, 1, 1],
  [2, 0.5, 0.7],
  [3.01, 0.3, 0.4],
];
const pluck: Partials = Array.from({ length: 9 }, (_, index) => {
  const n = index + 1;
  return [n * (1 + n * n * 0.00008), n ** -1.15, 1 / (1 + index * 0.55)] as const;
});

/** The same noise each time, so a sound never changes. */
function noise() {
  let seed = 0x2545f491;
  return () => {
    seed ^= seed << 13;
    seed ^= seed >>> 17;
    seed ^= seed << 5;
    return seed / 0x80000000;
  };
}

function add(out: Float32Array, note: Note, rate: number) {
  const voice = note.voice ?? "mallet";
  const length = note.length ?? 0.3;
  const base = pitch(note.step);
  const gain = note.gain ?? 1;
  const random = noise();
  if (voice === "air") {
    // A band-pass filter that moves from the first step to the last one.
    const size = Math.min(out.length, Math.floor(length * rate));
    const range = Math.log(pitch(note.to ?? note.step) / base);
    let low = 0;
    let band = 0;
    for (let i = 0; i < size; i++) {
      const part = i / size;
      const f = 2 * Math.sin((Math.PI * base * Math.exp(range * part) * 1.6) / rate);
      low += f * band;
      band += f * (random() - low - 0.5 * band);
      out[i] = (out[i] ?? 0) + band * gain * 0.6 * Math.sin(Math.PI * part) ** 1.5;
    }
    return;
  }
  const table = { mallet, glass, wood, thud, pluck }[voice];
  const attack = voice === "wood" || voice === "glass" ? 0.0008 : 0.002;
  for (const [ratio, share, life] of table) {
    if (base * ratio > rate * 0.4) continue;
    const size = Math.min(out.length, Math.floor(length * life * rate));
    const fall = Math.exp(-6.9 / size);
    const turn = (2 * Math.PI * base * ratio) / rate;
    const start = attack * rate;
    if (voice === "thud") {
      // A weight starts high and drops to its pitch.
      let phase = 0;
      for (let i = 0; i < size; i++) {
        phase += turn * (1 + 1.4 * Math.exp((-i / rate) * 70));
        out[i] =
          (out[i] ?? 0) + Math.sin(phase) * share * gain * fall ** i * Math.min(1, i / start);
      }
      continue;
    }
    // A sine that fades, from its last two samples: much faster than one Math.sin each.
    const swing = 2 * fall * Math.cos(turn);
    const loss = fall * fall;
    let before = 0;
    let now = share * gain * fall * Math.sin(turn);
    for (let i = 1; i < size; i++) {
      out[i] = (out[i] ?? 0) + (i < start ? (now * i) / start : now);
      const next = swing * now - loss * before;
      before = now;
      now = next;
    }
  }
  // The contact: a few milliseconds of noise make a tone sound like an object.
  const hit = { mallet: 0.16, glass: 0.08, wood: 0.5, thud: 0.4, pluck: 0.14 }[voice] * gain;
  const size = Math.min(out.length, Math.floor(0.006 * rate));
  let smooth = 0;
  for (let i = 0; i < size; i++) {
    smooth += (random() - smooth) * 0.45;
    out[i] = (out[i] ?? 0) + smooth * hit * (1 - i / size) ** 2;
  }
}

/** A small room: four echoes in a loop, spread by two all-pass filters. */
function echo(input: Float32Array, rate: number, shift: number): Float32Array {
  const out = new Float32Array(input.length);
  for (const [time, back] of [
    [0.0297, 0.74],
    [0.0371, 0.71],
    [0.0411, 0.69],
    [0.0437, 0.67],
  ] as const) {
    const line = new Float32Array(Math.floor(time * rate) + shift);
    let place = 0;
    let dull = 0;
    for (let i = 0; i < input.length; i++) {
      const value = line[place] ?? 0;
      dull += (value - dull) * 0.55;
      line[place] = (input[i] ?? 0) + dull * back;
      if (++place === line.length) place = 0;
      out[i] = (out[i] ?? 0) + value * 0.25;
    }
  }
  for (const time of [0.005, 0.0017]) {
    const line = new Float32Array(Math.floor(time * rate) + shift);
    let place = 0;
    for (let i = 0; i < out.length; i++) {
      const value = line[place] ?? 0;
      const sum = (out[i] ?? 0) + value * 0.6;
      line[place] = sum;
      if (++place === line.length) place = 0;
      out[i] = value - sum * 0.6;
    }
  }
  return out;
}

/** The loudest 50 ms in dB after a filter that takes out what a small speaker cannot play. */
export function loudness(sides: readonly Float32Array[], rate: number): number {
  const window = Math.floor(0.05 * rate);
  const keep = Math.exp((-2 * Math.PI * 300) / rate);
  let best = 0;
  const power = new Float32Array(sides[0]?.length ?? 0);
  for (const side of sides) {
    let a = 0;
    let b = 0;
    let lastIn = 0;
    let lastA = 0;
    for (let i = 0; i < side.length; i++) {
      const value = side[i] ?? 0;
      a = keep * (a + value - lastIn);
      b = keep * (b + a - lastA);
      lastIn = value;
      lastA = a;
      power[i] = (power[i] ?? 0) + (b * b) / sides.length;
    }
  }
  let sum = 0;
  for (let i = 0; i < power.length; i++) {
    sum += (power[i] ?? 0) - (i >= window ? (power[i - window] ?? 0) : 0);
    if (sum > best) best = sum;
  }
  return 10 * Math.log10(best / window + 1e-12);
}

const ceiling = 0.7;
/** Left and right samples of one sound, at its level, with no clipping. */
export function render({ notes, level, room = 0 }: Score, rate: number) {
  const end = Math.max(...notes.map((note) => (note.at ?? 0) + (note.length ?? 0.3)));
  const size = Math.ceil((end + (room ? 0.45 : 0.01)) * rate);
  const left = new Float32Array(size);
  const right = new Float32Array(size);
  const send = new Float32Array(room ? size : 0);
  for (const note of notes) {
    const from = Math.floor((note.at ?? 0) * rate);
    const line = new Float32Array(Math.min(size - from, Math.ceil((note.length ?? 0.3) * rate)));
    add(line, note, rate);
    const angle = (((note.pan ?? 0) + 1) * Math.PI) / 4;
    const toLeft = Math.cos(angle) * Math.SQRT2;
    const toRight = Math.sin(angle) * Math.SQRT2;
    for (let i = 0; i < line.length; i++) {
      const value = line[i] ?? 0;
      left[from + i] = (left[from + i] ?? 0) + value * toLeft;
      right[from + i] = (right[from + i] ?? 0) + value * toRight;
      if (room) send[from + i] = (send[from + i] ?? 0) + value;
    }
  }
  if (room)
    for (const [side, shift] of [
      [left, 0],
      [right, 23],
    ] as const) {
      const wet = echo(send, rate, shift);
      for (let i = 0; i < size; i++) side[i] = (side[i] ?? 0) + (wet[i] ?? 0) * room;
    }
  const gain = 10 ** ((level - loudness([left, right], rate)) / 20);
  const fade = Math.min(size, Math.floor(0.012 * rate));
  for (const side of [left, right])
    for (let i = 0; i < size; i++) {
      let value = (side[i] ?? 0) * gain;
      const over = Math.abs(value) - ceiling;
      if (over > 0)
        value =
          Math.sign(value) * (ceiling + (0.95 - ceiling) * Math.tanh(over / (0.95 - ceiling)));
      side[i] = value * Math.min(1, (size - 1 - i) / fade);
    }
  return { left, right };
}
