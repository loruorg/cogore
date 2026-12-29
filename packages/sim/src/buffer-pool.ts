import { FRAME_MAX_BYTES, type ReturnFrameMessage } from "./packet";

/** One worker owns three buffers across all runs. Old reader loans remain
 * attached until return; resetting an epoch does not allocate replacements. */
export class FrameBufferPool {
  #epoch = 0;
  #initialized = false;
  #available: ArrayBuffer[] = [];
  readonly #inFlight = Array.from({ length: 3 }, () => ({ active: false, epoch: 0, sequence: 0 }));
  reset(epoch: number): void {
    this.#epoch = epoch;
    if (!this.#initialized) {
      this.#initialized = true;
      this.#available = [
        new ArrayBuffer(FRAME_MAX_BYTES),
        new ArrayBuffer(FRAME_MAX_BYTES),
        new ArrayBuffer(FRAME_MAX_BYTES),
      ];
    }
  }
  take(): ArrayBuffer | undefined {
    const value = this.#available.pop();
    return value;
  }
  sent(buffer: ArrayBuffer): void {
    if (buffer.byteLength !== FRAME_MAX_BYTES) throw new Error("Invalid display buffer size.");
    const header = new DataView(buffer);
    const epoch = header.getUint32(12, true);
    const sequence = header.getUint32(16, true);
    if (
      epoch !== this.#epoch ||
      this.#inFlight.some(
        (loan) => loan.active && loan.epoch === epoch && loan.sequence === sequence,
      )
    )
      throw new Error("Invalid display buffer loan.");
    const loan = this.#inFlight.find((entry) => !entry.active);
    if (!loan) throw new Error("All display buffers are borrowed.");
    loan.active = true;
    loan.epoch = epoch;
    loan.sequence = sequence;
  }
  receive(message: ReturnFrameMessage): boolean {
    if (message.buffer.byteLength !== FRAME_MAX_BYTES) return false;
    const header = new DataView(message.buffer);
    if (header.getUint32(12, true) !== message.epoch) return false;
    const sequence = header.getUint32(16, true);
    const loan = this.#inFlight.find(
      (entry) => entry.active && entry.epoch === message.epoch && entry.sequence === sequence,
    );
    if (!loan) return false;
    loan.active = false;
    this.#available.push(message.buffer);
    return true;
  }
  get available(): number {
    return this.#available.length;
  }
}
