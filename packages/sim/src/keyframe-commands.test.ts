import { describe, expect, it, vi } from "vitest";
import { KeyframeCommands } from "./keyframe-commands";
import type { KeyframeHost } from "./keyframe-history";
import type { KeyframeRun } from "./keyframe-store";

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

function fixture() {
  const memory = new WebAssembly.Memory({ initial: 1 });
  const data = new DataView(memory.buffer);
  let tick = 0;
  const frames = new Map<number, Uint8Array<ArrayBuffer>>();
  const host: KeyframeHost = {
    current_tick: () => tick,
    keyframes_begin: vi.fn(),
    keyframe_save: () => {
      data.setUint32(0, tick, true);
      return 4;
    },
    keyframe_ptr: () => 0,
    keyframe_prepare: () => 0,
    keyframe_restore: vi.fn(() => {
      tick = data.getUint32(0, true);
    }),
    keyframe_frame: (value) => {
      tick = value + 1;
      data.setUint32(32, value, true);
    },
    advance_summary: (count) => {
      tick += count;
      return false;
    },
    step_binary_window: (count) => {
      tick += count;
      return false;
    },
    frame_ptr: () => 32,
    frame_len: () => 4,
  };
  const store: KeyframeRun = {
    runId: "test",
    storedBytes: 0,
    frameCount: 0,
    pendingBytes: 0,
    put: vi.fn(async (key, value) => {
      frames.set(key, value.slice());
    }),
    get: vi.fn(async (key) => frames.get(key)?.slice()),
    close: vi.fn(async () => {}),
    delete: vi.fn(async () => {}),
  };
  const create = vi.fn(async () => store);
  const commands = new KeyframeCommands(
    host,
    memory,
    { maxFrameBytes: 1000, maxStoredBytes: 10_000, maxPendingBytes: 2000, maxFrames: 100 },
    create,
  );
  return { commands, host, store, create, frames };
}

describe("keyframe native command ownership", () => {
  it("waits for a pending write before replacement and rejects queued old work", async () => {
    const f = fixture();
    await f.commands.replace(() => {}, true);
    const write = deferred<void>();
    const entered = deferred<void>();
    vi.mocked(f.store.put).mockImplementationOnce(() => {
      entered.resolve();
      return write.promise;
    });
    const advancing = f.commands.advance(80, "live");
    const advanceRejected = expect(advancing).rejects.toThrow("replaced");
    const inject = vi.fn();
    const injected = f.commands.serial(inject);
    const injectRejected = expect(injected).rejects.toThrow("replaced");
    await entered.promise;
    const changed = vi.fn();
    const replacing = f.commands.replace(changed);
    await Promise.resolve();
    expect(changed).not.toHaveBeenCalled();
    expect(f.host.current_tick()).toBe(1);
    write.resolve();
    await Promise.all([advanceRejected, injectRejected, replacing]);
    expect(inject).not.toHaveBeenCalled();
    expect(changed).toHaveBeenCalledOnce();
    expect(f.store.delete).toHaveBeenCalledOnce();
  });

  it("removes an opened store after a load race and only installs the latest run", async () => {
    const f = fixture();
    const opening = deferred<KeyframeRun>();
    const entered = deferred<void>();
    f.create.mockImplementationOnce(() => {
      entered.resolve();
      return opening.promise;
    });
    const first = f.commands.replace(() => {}, true);
    const rejected = expect(first).rejects.toThrow("replaced");
    await entered.promise;
    const stale = vi.fn();
    const skipped = f.commands.replace(stale);
    const skippedRejected = expect(skipped).rejects.toThrow("replaced");
    const latest = vi.fn();
    const last = f.commands.replace(latest, true);
    opening.resolve(f.store);
    await Promise.all([rejected, skippedRejected, last]);
    expect(stale).not.toHaveBeenCalled();
    expect(latest).toHaveBeenCalledOnce();
    expect(f.store.delete).toHaveBeenCalledOnce();
    expect(f.host.keyframes_begin).toHaveBeenCalledOnce();
    await f.commands.advance(2, "scored");
    expect(f.host.current_tick()).toBe(2);
    await f.commands.close();
    expect(f.store.delete).toHaveBeenCalledTimes(2);
  });

  it("orders scrub, injection, the next step and pause with exact current recovery", async () => {
    const f = fixture();
    await f.commands.replace(() => {}, true);
    await f.commands.advance(80, "live");
    const read = deferred<Uint8Array<ArrayBuffer> | undefined>();
    const entered = deferred<void>();
    vi.mocked(f.store.get).mockImplementationOnce(() => {
      entered.resolve();
      return read.promise;
    });
    const scrub = f.commands.scrub(20, false);
    const observed: number[] = [];
    const injected = f.commands.serial(() => observed.push(f.host.current_tick()));
    const step = f.commands.advance(1, "live");
    const paused = f.commands.idle().then(() => observed.push(f.host.current_tick()));
    await entered.promise;
    expect(observed).toEqual([]);
    read.resolve(f.frames.get(0));
    expect(new DataView(await scrub).getUint32(0, true)).toBe(20);
    await Promise.all([injected, step, paused]);
    expect(observed).toEqual([80, 81]);
    await f.commands.close();
  });

  it("deletes a store replaced between open and command installation", async () => {
    const f = fixture();
    let replacement: Promise<unknown> | undefined;
    const latest = vi.fn();
    vi.mocked(f.host.keyframes_begin).mockImplementationOnce(() => {
      queueMicrotask(() => {
        replacement = f.commands.replace(latest, true);
      });
    });
    await expect(f.commands.replace(() => {}, true)).rejects.toThrow("replaced");
    expect(replacement).toBeDefined();
    await replacement;
    expect(latest).toHaveBeenCalledOnce();
    expect(f.store.delete).toHaveBeenCalledOnce();
    await f.commands.advance(1, "live");
    expect(f.host.current_tick()).toBe(1);
    await f.commands.close();
    expect(f.store.delete).toHaveBeenCalledTimes(2);
  });

  it("does not mutate the native host after a failed store deletion", async () => {
    const f = fixture();
    await f.commands.replace(() => {}, true);
    vi.mocked(f.store.delete).mockRejectedValueOnce(new Error("storage failure"));
    const changed = vi.fn();
    await expect(f.commands.replace(changed)).rejects.toThrow("storage failure");
    expect(changed).not.toHaveBeenCalled();
    await f.commands.replace(changed);
    expect(changed).toHaveBeenCalledOnce();
  });
});
