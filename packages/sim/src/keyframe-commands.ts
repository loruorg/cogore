import { KeyframeHistory, type KeyframeHost } from "./keyframe-history";
import { type KeyframeLimits, type KeyframeRun, openKeyframeRun } from "./keyframe-store";

/** One native host has one command owner. A replacement invalidates pending
 * commands at once, but waits for their state recovery before changing it. */
export class KeyframeCommands {
  readonly #host: KeyframeHost;
  readonly #memory: WebAssembly.Memory;
  readonly #limits: KeyframeLimits;
  readonly #create: (limits: KeyframeLimits) => Promise<KeyframeRun>;
  #generation = 0;
  #history: KeyframeHistory | undefined;
  #tail: Promise<unknown> = Promise.resolve();

  constructor(
    host: KeyframeHost,
    memory: WebAssembly.Memory,
    limits: KeyframeLimits,
    create: (limits: KeyframeLimits) => Promise<KeyframeRun> = openKeyframeRun,
  ) {
    this.#host = host;
    this.#memory = memory;
    this.#limits = limits;
    this.#create = create;
  }

  #check(generation: number): void {
    if (generation !== this.#generation) throw new Error("The replay run was replaced.");
  }

  #append<T>(operation: () => T | Promise<T>): Promise<T> {
    const next = this.#tail.then(operation);
    this.#tail = next.then(
      () => undefined,
      () => undefined,
    );
    return next;
  }

  /** Load, setBoard and a new run use this before any native mutation. */
  replace<T>(initialize: () => T, record = false): Promise<T> {
    const generation = ++this.#generation;
    const prior = this.#history;
    this.#history = undefined;
    return this.#append(async () => {
      // Even a superseded replacement must settle and remove its own store.
      // The generation already stops old commands after each pending copy.
      await prior?.delete();
      this.#check(generation);
      const result = initialize();
      if (record) {
        const history = await KeyframeHistory.open(
          this.#host,
          this.#memory,
          this.#limits,
          () => generation === this.#generation,
          this.#create,
        );
        try {
          this.#check(generation);
          this.#history = history;
        } catch (error) {
          // A replacement can run after open resolves but before this await
          // resumes. That new history has no owner yet; close it here.
          await history.delete();
          throw error;
        }
      }
      return result;
    });
  }

  /** These commands must not call replace while they own the queue. */
  serial<T>(operation: () => T | Promise<T>): Promise<T> {
    const generation = this.#generation;
    return this.#append(async () => {
      this.#check(generation);
      const result = await operation();
      this.#check(generation);
      return result;
    });
  }

  advance(count: number, mode: "live" | "scored", missed = false): Promise<boolean> {
    return this.serial(() => {
      if (!this.#history) throw new Error("Start a replay run first.");
      return this.#history.advance(count, mode, missed);
    });
  }

  scrub(tick: number, complete: boolean): Promise<ArrayBuffer> {
    return this.serial(() => {
      if (!this.#history) throw new Error("Start a replay run first.");
      return this.#history.scrub(tick, complete);
    });
  }

  idle(): Promise<void> {
    return this.serial(() => undefined);
  }

  /** A close waits for pending copies and recovery, then removes this run. */
  close(): Promise<void> {
    return this.replace(() => undefined);
  }
}
