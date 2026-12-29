/** Candidate worker adapter. The public worker does not use it until the
 * complete memory, timing, and browser checks pass. */
import { KeyframeBuffer } from "./keyframe-buffers";
import { type KeyframeLimits, type KeyframeRun, openKeyframeRun } from "./keyframe-store";

export interface KeyframeHost {
  current_tick(): number;
  keyframes_begin(run: Uint8Array, maximumBytes: number): void;
  keyframe_save(): number;
  keyframe_ptr(): number;
  keyframe_prepare(length: number): number;
  keyframe_restore(): void;
  keyframe_frame(tick: number, complete: boolean): void;
  advance_summary(count: number): boolean;
  step_binary_window(count: number, missed: boolean, continuing: boolean): boolean;
  frame_ptr(): number;
  frame_len(): number;
}

const replaced = () => new Error("The replay run was replaced.");

export class KeyframeHistory {
  readonly #host: KeyframeHost;
  readonly #memory: WebAssembly.Memory;
  readonly #store: KeyframeRun;
  readonly #alive: () => boolean;
  #closed = false;
  #tail: Promise<unknown> = Promise.resolve();
  #temporaryBytes = 0;
  #failure: unknown;
  #closing: Promise<void> | undefined;

  private constructor(
    host: KeyframeHost,
    memory: WebAssembly.Memory,
    store: KeyframeRun,
    alive: () => boolean,
  ) {
    this.#host = host;
    this.#memory = memory;
    this.#store = store;
    this.#alive = alive;
  }

  static async open(
    host: KeyframeHost,
    memory: WebAssembly.Memory,
    limits: KeyframeLimits,
    alive: () => boolean,
    create: (limits: KeyframeLimits) => Promise<KeyframeRun> = openKeyframeRun,
  ): Promise<KeyframeHistory> {
    const store = await create(limits);
    try {
      if (!alive()) throw replaced();
      host.keyframes_begin(crypto.getRandomValues(new Uint8Array(32)), limits.maxFrameBytes);
      return new KeyframeHistory(host, memory, store, alive);
    } catch (error) {
      await store.delete();
      throw error;
    }
  }

  get pendingBytes(): number {
    return this.#store.pendingBytes;
  }
  get temporaryBytes(): number {
    return this.#temporaryBytes;
  }
  get storedBytes(): number {
    return this.#store.storedBytes;
  }
  get frameCount(): number {
    return this.#store.frameCount;
  }

  #check(): void {
    if (this.#closed || !this.#alive()) throw replaced();
    if (this.#failure) throw this.#failure;
  }

  /** Injection and transport commands use the same queue as storage and scrub. */
  serial<T>(operation: () => T | Promise<T>): Promise<T> {
    const next = this.#tail.then(() => {
      this.#check();
      return operation();
    });
    this.#tail = next.then(
      () => undefined,
      () => undefined,
    );
    return next;
  }

  /** Pause waits for this before it creates the final frame acknowledgement. */
  idle(): Promise<void> {
    return this.serial(() => undefined);
  }

  #copyState(): Uint8Array<ArrayBuffer> {
    const length = this.#host.keyframe_save();
    const result = new Uint8Array(length);
    result.set(new Uint8Array(this.#memory.buffer, this.#host.keyframe_ptr(), length));
    return result;
  }

  #restore(bytes: Uint8Array): void {
    const pointer = this.#host.keyframe_prepare(bytes.byteLength);
    new Uint8Array(this.#memory.buffer, pointer, bytes.byteLength).set(bytes);
    this.#host.keyframe_restore();
  }

  #recover(bytes: Uint8Array): void {
    try {
      this.#restore(bytes);
    } catch (error) {
      // A failed current-state recovery takes priority over a display result.
      // Later commands must not use an unknown or missing model state.
      this.#failure = error;
      throw error;
    }
  }

  async #readState(tick: number): Promise<KeyframeBuffer> {
    const bytes = await this.#store.get(tick);
    if (!bytes) throw new Error("The stored replay keyframe is missing.");
    return KeyframeBuffer.adopt(bytes);
  }

  async #capture(): Promise<void> {
    const tick = this.#host.current_tick() - 1;
    if (tick < 0 || tick % 50 !== 0) return;
    const owned = KeyframeBuffer.adopt(this.#copyState());
    this.#temporaryBytes = owned.byteLength;
    try {
      await owned.use("write", (bytes) => this.#store.put(tick, bytes));
      this.#check();
    } catch (error) {
      // No later command can move past a missing historical keyframe.
      this.#failure = error;
      throw error;
    } finally {
      try {
        owned.release();
      } finally {
        this.#temporaryBytes = 0;
      }
    }
  }

  /** Keys are completed frame ticks 0, 50, 100...; the envelope stores the
   * next tick. Every historical frame needs at most 49 additional ticks. */
  advance(count: number, mode: "live" | "scored", missed = false): Promise<boolean> {
    return this.serial(async () => {
      const maximum = mode === "scored" ? 864_000 : 10_000;
      if (!Number.isSafeInteger(count) || count < 0 || count > maximum)
        throw new Error("Step count is out of range.");
      let remaining = count;
      let complete = false;
      let continuing = false;
      do {
        this.#check();
        const before = this.#host.current_tick();
        const untilKeyframe = before === 0 ? 1 : 50 - ((before - 1) % 50);
        const steps = Math.min(remaining, untilKeyframe);
        complete =
          mode === "live"
            ? this.#host.step_binary_window(steps, missed, continuing)
            : this.#host.advance_summary(steps);
        const advanced = this.#host.current_tick() - before;
        if (advanced < 0 || advanced > steps) throw new Error("Invalid simulator cursor.");
        if (advanced > 0) await this.#capture();
        this.#check();
        remaining -= advanced;
        continuing = true;
        if (complete || advanced < steps || steps === 0) break;
      } while (remaining > 0);
      return complete;
    });
  }

  /** The copied packet can leave the worker only after current state is back. */
  scrub(tick: number, complete: boolean): Promise<ArrayBuffer> {
    return this.serial(async () => {
      const cursor = this.#host.current_tick();
      if (!Number.isSafeInteger(tick) || tick < 0 || tick >= cursor)
        throw new Error("This tick has not run yet.");
      const saved = KeyframeBuffer.adopt(this.#copyState());
      let stored: KeyframeBuffer | undefined;
      this.#temporaryBytes = saved.byteLength;
      let changed = false;
      try {
        // get() returns sole ownership only after its IDB transaction settles.
        stored = await this.#readState(Math.floor(tick / 50) * 50);
        this.#check();
        this.#temporaryBytes += stored.byteLength;
        // A cross-layout error can consume the old graph. Its retained plan
        // and this saved buffer still permit exact recovery in finally.
        changed = true;
        await stored.use("read", (bytes) => this.#restore(bytes));
        // The model has copied and consumed these bytes. Keep only the saved
        // current state through display replay and its finally recovery.
        stored.release();
        this.#temporaryBytes = saved.byteLength;
        this.#check();
        this.#host.keyframe_frame(tick, complete);
        const packet = this.#memory.buffer.slice(
          this.#host.frame_ptr(),
          this.#host.frame_ptr() + this.#host.frame_len(),
        );
        this.#temporaryBytes += packet.byteLength;
        return packet as ArrayBuffer;
      } finally {
        try {
          if (changed) await saved.use("read", (bytes) => this.#recover(bytes));
        } finally {
          try {
            stored?.release();
          } finally {
            try {
              saved.release();
            } finally {
              this.#temporaryBytes = 0;
            }
          }
        }
      }
    });
  }

  /** Invalidate first. Pending work settles before this run alone is deleted. */
  delete(): Promise<void> {
    this.#closed = true;
    this.#closing ??= this.#tail.then(() => this.#store.delete());
    return this.#closing;
  }
}
