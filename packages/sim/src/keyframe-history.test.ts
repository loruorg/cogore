import { describe, expect, it, vi } from "vitest";
import { KeyframeBuffer } from "./keyframe-buffers";
import { KeyframeHistory, type KeyframeHost } from "./keyframe-history";
import type { KeyframeRun } from "./keyframe-store";

function fixture(stopAt = 200) {
  const memory = new WebAssembly.Memory({ initial: 1 });
  const data = new DataView(memory.buffer);
  let tick = 0;
  let alive = true;
  const frames = new Map<number, Uint8Array<ArrayBuffer>>();
  const host: KeyframeHost = {
    current_tick: () => tick,
    keyframes_begin: vi.fn(),
    keyframe_save: vi.fn(() => {
      data.setUint32(0, tick, true);
      return 4;
    }),
    keyframe_ptr: () => 0,
    keyframe_prepare: () => 0,
    keyframe_restore: vi.fn(() => {
      tick = data.getUint32(0, true);
    }),
    keyframe_frame: vi.fn((target) => {
      if (target + 1 - tick > 49) throw new Error("unbounded replay");
      tick = target + 1;
      data.setUint32(128, target, true);
    }),
    advance_summary: vi.fn((count) => {
      tick += count;
      return tick >= stopAt;
    }),
    step_binary_window: vi.fn((count) => {
      tick += count;
      return tick >= stopAt;
    }),
    frame_ptr: () => 128,
    frame_len: () => 4,
  };
  const store: KeyframeRun = {
    runId: "test",
    get storedBytes() {
      return frames.size * 4;
    },
    get frameCount() {
      return frames.size;
    },
    pendingBytes: 0,
    put: vi.fn(async (key, bytes) => {
      expect(bytes.byteOffset).toBe(0);
      expect(bytes.byteLength).toBe(bytes.buffer.byteLength);
      frames.set(key, bytes.slice());
    }),
    get: vi.fn(async (key) => {
      const frame = frames.get(key);
      if (!frame) throw new Error("missing keyframe");
      return frame.slice();
    }),
    close: vi.fn(async () => {}),
    delete: vi.fn(async () => {
      frames.clear();
    }),
  };
  return {
    host,
    memory,
    store,
    frames,
    replace() {
      alive = false;
    },
    async open() {
      return KeyframeHistory.open(
        host,
        memory,
        {
          maxFrameBytes: 1000,
          maxStoredBytes: 10_000,
          maxFrames: 1000,
          maxPendingBytes: 2000,
        },
        () => alive,
        async () => store,
      );
    },
  };
}
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((done, fail) => {
    resolve = done;
    reject = fail;
  });
  return { promise, resolve, reject };
}

function expectReleased(bytes: Uint8Array) {
  const prototype = ArrayBuffer.prototype as ArrayBuffer & { transfer?: unknown };
  if (typeof prototype.transfer === "function") expect(bytes.byteLength).toBe(0);
}

describe("exact keyframe worker adapter", () => {
  it("keeps the full scored duration separate from the public step limit", async () => {
    const f = fixture(10_001);
    const history = await f.open();
    await expect(history.advance(10_001, "live")).rejects.toThrow("out of range");
    await expect(history.advance(864_001, "scored")).rejects.toThrow("out of range");
    await expect(history.advance(10_001, "scored")).resolves.toBe(true);
    expect(f.host.current_tick()).toBe(10_001);
    expect([...f.frames.keys()]).toEqual(Array.from({ length: 201 }, (_, index) => index * 50));
    expect(vi.mocked(f.host.advance_summary).mock.calls.every(([count]) => count <= 50)).toBe(true);
    const packet = await history.scrub(9_999, true);
    expect(new DataView(packet).getUint32(0, true)).toBe(9_999);
    expect(f.host.current_tick()).toBe(10_001);
  });
  it("stores every 50th completed frame and restores current time after every scrub", async () => {
    const f = fixture();
    const history = await f.open();
    await history.advance(173, "live", true);
    expect([...f.frames.keys()]).toEqual([0, 50, 100, 150]);
    expect(vi.mocked(f.host.step_binary_window).mock.calls).toEqual([
      [1, true, false],
      [50, true, true],
      [50, true, true],
      [50, true, true],
      [22, true, true],
    ]);
    for (const tick of [0, 49, 50, 99, 100, 149, 150, 172]) {
      const packet = await history.scrub(tick, false);
      expect(new DataView(packet).getUint32(0, true)).toBe(tick);
      expect(f.host.current_tick()).toBe(173);
    }
    expect(history.temporaryBytes).toBe(0);
    await history.advance(1, "live");
    expect(f.host.current_tick()).toBe(174);
  });

  it("does not let a later command or pause pass a pending write", async () => {
    const f = fixture();
    const history = await f.open();
    const write = deferred<void>();
    vi.mocked(f.store.put).mockImplementationOnce(() => write.promise);
    const first = history.advance(1, "live");
    const injection = vi.fn();
    const second = history.serial(injection);
    const pause = vi.fn();
    const paused = history.idle().then(pause);
    await Promise.resolve();
    expect(injection).not.toHaveBeenCalled();
    expect(pause).not.toHaveBeenCalled();
    expect(history.temporaryBytes).toBe(4);
    write.resolve();
    await Promise.all([first, second, paused]);
    expect(injection).toHaveBeenCalledOnce();
    expect(pause).toHaveBeenCalledOnce();
  });

  it("rejects a replaced run after a read without restoring old state into the new run", async () => {
    const f = fixture();
    const history = await f.open();
    await history.advance(80, "scored");
    const read = deferred<Uint8Array<ArrayBuffer>>();
    vi.mocked(f.store.get).mockImplementationOnce(() => read.promise);
    const scrub = history.scrub(20, false);
    await Promise.resolve();
    f.replace();
    const saved = f.frames.get(0);
    if (!saved) throw new Error("The fixture keyframe is missing.");
    read.resolve(saved.slice());
    await expect(scrub).rejects.toThrow("replaced");
    expect(f.host.keyframe_restore).not.toHaveBeenCalled();
    expect(f.host.current_tick()).toBe(80);
    await history.delete();
  });

  it("restores current state after an old-state or display failure", async () => {
    for (const stage of ["restore", "frame"] as const) {
      const f = fixture();
      const history = await f.open();
      await history.advance(80, "scored");
      if (stage === "restore") {
        vi.mocked(f.host.keyframe_restore).mockImplementationOnce(() => {
          throw new Error("state failure");
        });
      } else {
        vi.mocked(f.host.keyframe_frame).mockImplementationOnce(() => {
          throw new Error("state failure");
        });
      }
      await expect(history.scrub(20, false)).rejects.toThrow("state failure");
      expect(f.host.current_tick()).toBe(80);
      await history.advance(1, "scored");
      expect(f.host.current_tick()).toBe(81);
    }
  });

  it("stops after a missing write and settles deletion without a later revival", async () => {
    const f = fixture();
    const history = await f.open();
    vi.mocked(f.store.put).mockRejectedValueOnce(new Error("quota"));
    await expect(history.advance(10, "scored")).rejects.toThrow("quota");
    await expect(history.advance(10, "scored")).rejects.toThrow("quota");
    expect(f.host.current_tick()).toBe(1);
    await Promise.all([history.delete(), history.delete()]);
    expect(f.store.delete).toHaveBeenCalledOnce();
    await expect(history.idle()).rejects.toThrow("replaced");
  });

  it("keeps stop-on-fail at the actual completed tick", async () => {
    const f = fixture();
    const history = await f.open();
    vi.mocked(f.host.advance_summary).mockImplementation((count) => {
      // The physical host stops at tick 8 rather than completing the batch.
      return f.host.step_binary_window(Math.min(count, 8 - f.host.current_tick()), false, false);
    });
    await history.advance(100, "scored");
    expect(f.host.current_tick()).toBe(8);
    expect([...f.frames.keys()]).toEqual([0]);
  });

  it("releases write bytes only after storage settles, including rejection", async () => {
    for (const failed of [false, true]) {
      const f = fixture();
      const history = await f.open();
      const pending = deferred<void>();
      let loan: Uint8Array | undefined;
      vi.mocked(f.store.put).mockImplementationOnce((_tick, bytes) => {
        loan = bytes;
        return pending.promise;
      });
      const advance = history.advance(1, "scored");
      await vi.waitFor(() => expect(loan?.byteLength).toBe(4));
      if (!loan) throw new Error("The write loan is missing.");
      expect(history.temporaryBytes).toBe(4);
      expect(new DataView(loan.buffer).getUint32(0, true)).toBe(1);
      if (failed) {
        const rejected = expect(advance).rejects.toThrow("write failed");
        pending.reject(new Error("write failed"));
        await rejected;
      } else {
        pending.resolve();
        await advance;
      }
      expectReleased(loan);
      expect(history.temporaryBytes).toBe(0);
    }
  });

  it("releases private replay bytes but keeps the returned display packet attached", async () => {
    const f = fixture();
    const history = await f.open();
    await history.advance(80, "scored");
    const adoption = vi.spyOn(KeyframeBuffer, "adopt");
    try {
      const packet = await history.scrub(20, false);
      expect(adoption).toHaveBeenCalledTimes(2);
      for (const [bytes] of adoption.mock.calls) expectReleased(bytes);
      expect(packet.byteLength).toBe(4);
      expect(new DataView(packet).getUint32(0, true)).toBe(20);
      expect(f.host.current_tick()).toBe(80);
      expect(history.temporaryBytes).toBe(0);
    } finally {
      adoption.mockRestore();
    }
  });

  it("keeps current bytes through a pending read and releases them after rejection", async () => {
    const f = fixture();
    const history = await f.open();
    await history.advance(80, "scored");
    const read = deferred<Uint8Array<ArrayBuffer>>();
    vi.mocked(f.store.get).mockImplementationOnce(() => read.promise);
    const adoption = vi.spyOn(KeyframeBuffer, "adopt");
    try {
      const scrub = history.scrub(20, false);
      await vi.waitFor(() => expect(adoption).toHaveBeenCalledOnce());
      const saved = adoption.mock.calls[0]?.[0];
      if (!saved) throw new Error("The saved current state is missing.");
      expect(saved.byteLength).toBe(4);
      const rejected = expect(scrub).rejects.toThrow("read failed");
      read.reject(new Error("read failed"));
      await rejected;
      expectReleased(saved);
      expect(f.host.keyframe_restore).not.toHaveBeenCalled();
      expect(f.host.current_tick()).toBe(80);
      expect(history.temporaryBytes).toBe(0);
      await history.advance(1, "scored");
      expect(f.host.current_tick()).toBe(81);
    } finally {
      adoption.mockRestore();
    }
  });

  it("releases all private bytes when current-state recovery fails and blocks later work", async () => {
    const f = fixture();
    const history = await f.open();
    await history.advance(80, "scored");
    const restore = vi.mocked(f.host.keyframe_restore).getMockImplementation();
    if (!restore) throw new Error("The restore implementation is missing.");
    vi.mocked(f.host.keyframe_restore)
      .mockImplementationOnce(() => restore())
      .mockImplementationOnce(() => {
        throw new Error("current recovery failed");
      });
    const adoption = vi.spyOn(KeyframeBuffer, "adopt");
    try {
      await expect(history.scrub(20, false)).rejects.toThrow("current recovery failed");
      expect(adoption).toHaveBeenCalledTimes(2);
      for (const [bytes] of adoption.mock.calls) expectReleased(bytes);
      expect(history.temporaryBytes).toBe(0);
      await expect(history.advance(1, "scored")).rejects.toThrow("current recovery failed");
    } finally {
      adoption.mockRestore();
    }
  });
});
