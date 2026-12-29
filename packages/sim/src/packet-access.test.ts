import { describe, expect, it, vi } from "vitest";
import { PacketAccess } from "./packet-access";

describe("native packet publication", () => {
  it("does not publish between async chunks and publishes the committed packet once", async () => {
    let resume!: () => void;
    let packet = 1;
    const sent: number[] = [];
    const access = new PacketAccess(() => publish());
    function publish() {
      if (!access.writing) sent.push(packet);
    }
    const operation = access.write(async () => {
      packet = 2;
      await new Promise<void>((resolve) => {
        resume = resolve;
      });
      packet = 3;
    });
    publish();
    expect(sent).toEqual([]);
    await expect(access.write(() => {})).rejects.toThrow("already has a writer");
    resume();
    await operation;
    expect(sent).toEqual([3]);
  });

  it("releases publication only after a failed writer finishes state recovery", async () => {
    let resume!: () => void;
    const recover = vi.fn();
    const ready = vi.fn(() => expect(recover).toHaveBeenCalledOnce());
    const access = new PacketAccess(ready);
    const operation = access.write(async () => {
      try {
        throw new Error("historical read failed");
      } finally {
        await new Promise<void>((resolve) => {
          resume = resolve;
        });
        recover();
      }
    });
    const failed = expect(operation).rejects.toThrow("historical read failed");
    expect(access.writing).toBe(true);
    expect(ready).not.toHaveBeenCalled();
    resume();
    await failed;
    expect(access.writing).toBe(false);
    expect(ready).toHaveBeenCalledOnce();
  });
});
