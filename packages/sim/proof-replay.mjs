// Direct WASM proof calls use the same 50-tick stored-state path as the worker.
// This in-memory fixture store is not a host memory or IndexedDB measurement.
export class ProofReplay {
  #memory;
  #runs = new WeakMap();
  constructor(memory) {
    this.#memory = memory;
  }
  #save(host) {
    const length = host.keyframe_save();
    return new Uint8Array(this.#memory.buffer, host.keyframe_ptr(), length).slice();
  }
  #restore(host, bytes) {
    const pointer = host.keyframe_prepare(bytes.length);
    new Uint8Array(this.#memory.buffer, pointer, bytes.length).set(bytes);
    host.keyframe_restore();
  }
  #run(host) {
    let state = this.#runs.get(host);
    if (!state || state.epoch !== host.epoch()) {
      host.keyframes_begin(new Uint8Array(32).fill(47), 4_000_000);
      state = { epoch: host.epoch(), frames: new Map(), complete: false };
      this.#runs.set(host, state);
    }
    return state;
  }
  #capture(host, state) {
    const tick = host.current_tick() - 1;
    if (tick >= 0 && tick % 50 === 0) state.frames.set(tick, this.#save(host));
  }
  run(host, options) {
    if (host.scrub_binary) return host.run_summary ? host.run_summary(options) : host.run(options);
    host.begin_summary(options);
    const state = this.#run(host);
    do {
      const tick = host.current_tick();
      state.complete = host.advance_summary(tick === 0 ? 1 : 50 - ((tick - 1) % 50));
      this.#capture(host, state);
    } while (!state.complete);
    return host.summary();
  }
  step(host, count, missed) {
    if (host.scrub_binary) return host.step_binary(count, missed);
    const state = this.#run(host);
    let remaining = count;
    let continuing = false;
    do {
      const tick = host.current_tick();
      const steps = Math.min(remaining, tick === 0 ? 1 : 50 - ((tick - 1) % 50));
      state.complete = host.step_binary_window(steps, missed, continuing);
      const advanced = host.current_tick() - tick;
      if (advanced) this.#capture(host, state);
      remaining -= advanced;
      continuing = true;
      if (state.complete || advanced < steps || steps === 0) break;
    } while (remaining > 0);
    return state.complete;
  }
  scrub(host, tick) {
    if (host.scrub_binary) return host.scrub_binary(tick);
    let cursor;
    try {
      cursor = host.current_tick();
    } catch {
      throw new Error("Start a run first.");
    }
    if (tick >= cursor) throw new Error("This tick has not run yet.");
    const state = this.#run(host);
    const bytes = state.frames.get(Math.floor(tick / 50) * 50);
    if (!bytes) throw new Error("The proof keyframe is missing.");
    const saved = this.#save(host);
    try {
      this.#restore(host, bytes);
      host.keyframe_frame(tick, state.complete);
    } finally {
      this.#restore(host, saved);
    }
  }
}
