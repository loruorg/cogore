import type { Lesson } from "../lesson/schema.ts";

/**
 * What the learner knows, as a sample of possible learners. Each sample says for every
 * lesson "knows it" or not. Three things tie the lessons together:
 *
 * - A lesson is rarely known when one of its prerequisites is not (`leak`).
 * - A learner has a general level and a level in each track.
 * - Deeper lessons are known less often.
 *
 * An answer keeps the samples that explain it (resample), and a few Gibbs sweeps then make
 * them different again. So a right answer lifts the prerequisites, a wrong one lowers what
 * depends on the lesson, and both change the view of the track. All of it is seeded: the
 * same answers give the same result, so a saved test only needs its answers.
 */
export interface LessonNode {
  id: string;
  track: string;
  depth: Lesson["depth"];
  requires: readonly string[];
}
/** The learner's own guess before the test. It moves the start, never the evidence rule. */
export type Estimate = "new" | "some" | "strong";

const samples = 512;
const words = samples / 32;
const leak = 0.08;
const depthOffset = { foundation: -1.1, core: 0, advanced: 0.8, frontier: 1.5 } as const;
const depthNames = Object.keys(depthOffset) as (keyof typeof depthOffset)[];
const startLevel: Record<Estimate, number> = { new: -1.8, some: -0.2, strong: 1.2 };
const spreadGeneral = 1.3;
const spreadTrack = 1.4;

/** A small seeded random generator (32-bit state). */
export function random(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let value = state;
    value = Math.imul(value ^ (value >>> 15), value | 1);
    value ^= value + Math.imul(value ^ (value >>> 7), value | 61);
    return ((value ^ (value >>> 14)) >>> 0) / 4294967296;
  };
}

/** Lessons in an order where each one comes after what it requires, with edges by index. */
export function orderGraph(lessons: readonly LessonNode[]) {
  const byId = new Map(lessons.map((lesson) => [lesson.id, lesson]));
  const order: LessonNode[] = [];
  const seen = new Set<string>();
  const visit = (lesson: LessonNode) => {
    if (seen.has(lesson.id)) return;
    seen.add(lesson.id);
    for (const id of lesson.requires) {
      const before = byId.get(id);
      if (before) visit(before);
    }
    order.push(lesson);
  };
  for (const lesson of lessons) visit(lesson);
  const index = new Map(order.map((lesson, at) => [lesson.id, at]));
  const requires = order.map((lesson) =>
    lesson.requires.flatMap((id) => {
      const at = index.get(id);
      return at === undefined ? [] : [at];
    }),
  );
  const neededBy: number[][] = order.map(() => []);
  requires.forEach((list, at) => {
    for (const before of list) neededBy[before]?.push(at);
  });
  return { order, index, requires, neededBy };
}
export type Graph = ReturnType<typeof orderGraph>;

const logit = (p: number) => Math.log(p / (1 - p));
const sigmoid = (x: number) => 1 / (1 + Math.exp(-x));

export class Belief {
  private readonly size: number;
  private readonly known: Uint8Array;
  private general: Float64Array;
  private levels: Float64Array;
  private readonly trackOf: Uint8Array;
  private readonly depthOf: Uint8Array;
  private readonly tracks: number;
  /** Sum of the evidence of each lesson. */
  private readonly proof: Float64Array;
  private readonly bits: Uint32Array;
  private readonly next: () => number;
  private readonly start: number;
  private readonly graph: Graph;

  constructor(graph: Graph, seed: number, estimate: Estimate = "some") {
    this.graph = graph;
    this.size = graph.order.length;
    this.next = random(seed);
    this.start = startLevel[estimate];
    const names = [...new Set(graph.order.map((lesson) => lesson.track))];
    this.tracks = names.length;
    this.trackOf = Uint8Array.from(graph.order, (lesson) => names.indexOf(lesson.track));
    this.depthOf = Uint8Array.from(graph.order, (lesson) => depthNames.indexOf(lesson.depth));
    this.known = new Uint8Array(samples * this.size);
    this.general = new Float64Array(samples);
    this.levels = new Float64Array(samples * this.tracks);
    this.proof = new Float64Array(this.size);
    this.bits = new Uint32Array(this.size * words);
    for (let s = 0; s < samples; s++) {
      const general = this.start + spreadGeneral * this.normal();
      this.general[s] = general;
      for (let t = 0; t < this.tracks; t++)
        this.levels[s * this.tracks + t] = spreadTrack * this.normal();
      for (let i = 0; i < this.size; i++)
        this.known[s * this.size + i] = this.next() < this.chance(s, i) ? 1 : 0;
    }
    this.pack();
  }

  private normal() {
    return Math.sqrt(-2 * Math.log(1 - this.next())) * Math.cos(2 * Math.PI * this.next());
  }
  private ready(s: number, i: number, without = -1): boolean {
    for (const before of this.graph.requires[i] as number[])
      if (before !== without && !this.known[s * this.size + before]) return false;
    return true;
  }
  private open(s: number, i: number): number {
    return sigmoid(
      (this.general[s] as number) +
        (this.levels[s * this.tracks + (this.trackOf[i] as number)] as number) -
        depthOffset[depthNames[this.depthOf[i] as number] as "core"],
    );
  }
  private chance(s: number, i: number): number {
    return this.ready(s, i) ? this.open(s, i) : leak;
  }

  /** Adds evidence (a log likelihood ratio) about one lesson. */
  add(lesson: number, amount: number) {
    this.proof[lesson] = (this.proof[lesson] as number) + amount;
    this.resample(lesson, Math.exp(amount));
    this.sweep(2);
    this.pack();
  }

  private resample(lesson: number, ratio: number) {
    const weights = new Float64Array(samples);
    let total = 0;
    for (let s = 0; s < samples; s++) {
      total += this.known[s * this.size + lesson] ? ratio : 1;
      weights[s] = total;
    }
    const known = this.known.slice();
    const general = this.general.slice();
    const levels = this.levels.slice();
    const offset = this.next();
    let from = 0;
    for (let s = 0; s < samples; s++) {
      const point = ((s + offset) / samples) * total;
      while (from < samples - 1 && (weights[from] as number) < point) from++;
      this.known.set(known.subarray(from * this.size, (from + 1) * this.size), s * this.size);
      this.general[s] = general[from] as number;
      this.levels.set(
        levels.subarray(from * this.tracks, (from + 1) * this.tracks),
        s * this.tracks,
      );
    }
  }

  private sweep(times: number) {
    const depths = depthNames.length;
    const right = new Float64Array(this.tracks * depths);
    const total = new Float64Array(this.tracks * depths);
    const leakOdds = logit(leak);
    /** For each track and depth: the log odds of a lesson with all prerequisites, and what
     * a known or a missing lesson then says about a prerequisite. */
    const cells = this.tracks * depths;
    const odd = new Float64Array(cells);
    const forKnown = new Float64Array(cells);
    const forMissing = new Float64Array(cells);
    const cellOf = Uint16Array.from(
      this.trackOf,
      (track, i) => track * depths + (this.depthOf[i] as number),
    );
    for (let s = 0; s < samples; s++) {
      const base = s * this.size;
      for (let round = 0; round < times; round++) {
        for (let c = 0; c < cells; c++) {
          const x =
            (this.general[s] as number) +
            (this.levels[s * this.tracks + Math.floor(c / depths)] as number) -
            depthOffset[depthNames[c % depths] as "core"];
          const open = -Math.log1p(Math.exp(-x));
          odd[c] = x;
          forKnown[c] = open - Math.log(leak);
          forMissing[c] = open - x - Math.log(1 - leak);
        }
        for (let i = 0; i < this.size; i++) {
          let odds =
            (this.ready(s, i) ? (odd[cellOf[i] as number] as number) : leakOdds) +
            (this.proof[i] as number);
          for (const after of this.graph.neededBy[i] as number[])
            if (this.ready(s, after, i))
              odds += (this.known[base + after] ? forKnown : forMissing)[
                cellOf[after] as number
              ] as number;
          this.known[base + i] = this.next() < sigmoid(odds) ? 1 : 0;
        }
        right.fill(0);
        total.fill(0);
        for (let i = 0; i < this.size; i++) {
          if (!this.ready(s, i)) continue;
          const cell = cellOf[i] as number;
          total[cell] = (total[cell] as number) + 1;
          right[cell] = (right[cell] as number) + (this.known[base + i] as number);
        }
        this.moveLevels(s, right, total);
      }
    }
  }

  /** One Metropolis step for the general level and for each track level. */
  private moveLevels(s: number, right: Float64Array, total: Float64Array) {
    const depths = depthNames.length;
    const fit = (track: number, level: number) => {
      let sum = 0;
      for (let d = 0; d < depths; d++) {
        const all = total[track * depths + d] as number;
        if (!all) continue;
        const x = level - depthOffset[depthNames[d] as "core"];
        sum += (right[track * depths + d] as number) * x - all * Math.log1p(Math.exp(x));
      }
      return sum;
    };
    const general = this.general[s] as number;
    const moved = general + 0.8 * this.normal();
    let gain = ((general - this.start) ** 2 - (moved - this.start) ** 2) / (2 * spreadGeneral ** 2);
    for (let t = 0; t < this.tracks; t++) {
      const level = this.levels[s * this.tracks + t] as number;
      gain += fit(t, moved + level) - fit(t, general + level);
    }
    const now = Math.log(this.next()) < gain ? moved : general;
    this.general[s] = now;
    for (let t = 0; t < this.tracks; t++) {
      const at = s * this.tracks + t;
      const level = this.levels[at] as number;
      const other = level + 1.1 * this.normal();
      const change =
        fit(t, now + other) -
        fit(t, now + level) +
        (level ** 2 - other ** 2) / (2 * spreadTrack ** 2);
      if (Math.log(this.next()) < change) this.levels[at] = other;
    }
  }

  private pack() {
    this.bits.fill(0);
    for (let s = 0; s < samples; s++)
      for (let i = 0; i < this.size; i++)
        if (this.known[s * this.size + i]) {
          const at = i * words + (s >>> 5);
          this.bits[at] = (this.bits[at] as number) | (1 << (s & 31));
        }
  }

  /** The probability that the learner knows a lesson, never exactly 0 or 1. */
  probability(lesson: number): number {
    return (this.both(lesson, lesson) + 0.5) / (samples + 1);
  }
  /** The number of samples that know both lessons. */
  private both(a: number, b: number): number {
    let count = 0;
    for (let w = 0; w < words; w++) {
      let v = (this.bits[a * words + w] as number) & (this.bits[b * words + w] as number);
      v -= (v >>> 1) & 0x55555555;
      v = (v & 0x33333333) + ((v >>> 2) & 0x33333333);
      count += Math.imul((v + (v >>> 4)) & 0x0f0f0f0f, 0x01010101) >>> 24;
    }
    return count;
  }

  /**
   * The information, in bits, that a question on `lesson` is expected to give about all
   * `targets` together: how much the answer lowers the doubt about each one.
   */
  information(lesson: number, guess: number, slip: number, targets: readonly number[]): number {
    const knows = this.probability(lesson);
    const right = knows * (1 - slip) + (1 - knows) * guess;
    let sum = 0;
    for (const target of targets) {
      const p = this.probability(target);
      const joint = target === lesson ? p : Math.min(p, knows, this.both(lesson, target) / samples);
      // P(target known and answer right), from the two cases of the asked lesson.
      const rightAnd = joint * (1 - slip) + (p - joint) * guess;
      sum +=
        entropy(p) -
        right * entropy(rightAnd / right) -
        (1 - right) * entropy((p - rightAnd) / (1 - right));
    }
    return sum;
  }
}
function entropy(p: number): number {
  return p <= 0 || p >= 1 ? 0 : -(p * Math.log2(p) + (1 - p) * Math.log2(1 - p));
}
