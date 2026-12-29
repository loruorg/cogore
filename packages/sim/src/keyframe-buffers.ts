/** Isolated candidate. Store and worker integration are separate acceptance steps. */
export type KeyframeLoan = "read" | "write" | "display";
export type KeyframeBufferCode = "invalid" | "owned" | "busy" | "closed";
export class KeyframeBufferError extends Error {
  constructor(
    readonly code: KeyframeBufferCode,
    message: string,
  ) {
    super(message);
    this.name = "KeyframeBufferError";
  }
}

type TransferBuffer = ArrayBuffer & {
  transfer?: (length: number) => ArrayBuffer;
  resizable?: boolean;
};
const owners = new WeakSet<ArrayBuffer>();

function validLength(length: number): void {
  if (!Number.isSafeInteger(length) || length <= 0) {
    throw new KeyframeBufferError("invalid", "A state buffer needs a positive byte length.");
  }
}

export interface BufferRelease {
  alreadyReleased: boolean;
  detached: boolean;
  releasedBytes: number;
}

/** One full buffer with exclusive, awaited loans. adopt() transfers sole ownership
 * by contract: its caller must retain no view and have no pending operation.
 * A callback must not retain or transfer its loan, including in its return value.
 * A display packet must be a separate buffer, not a loan from a state buffer. */
export class KeyframeBuffer {
  #buffer: TransferBuffer | undefined;
  #loan: KeyframeLoan | undefined;
  readonly #allowTransfer: boolean;

  private constructor(buffer: ArrayBuffer, allowTransfer: boolean) {
    this.#buffer = buffer;
    this.#allowTransfer = allowTransfer;
    owners.add(buffer);
  }

  static allocate(
    byteLength: number,
    options: { transfer?: "auto" | "never" } = {},
  ): KeyframeBuffer {
    validLength(byteLength);
    return new KeyframeBuffer(new ArrayBuffer(byteLength), options.transfer !== "never");
  }

  /** No copy. Intended for a settled store.get() result or a new caller-owned view. */
  static adopt(bytes: Uint8Array, options: { transfer?: "auto" | "never" } = {}): KeyframeBuffer {
    if (
      !(bytes instanceof Uint8Array) ||
      !(bytes.buffer instanceof ArrayBuffer) ||
      bytes.byteOffset !== 0 ||
      bytes.byteLength === 0 ||
      bytes.byteLength !== bytes.buffer.byteLength ||
      (bytes.buffer as TransferBuffer).resizable
    ) {
      throw new KeyframeBufferError("invalid", "Adopt a full, fixed, non-shared state buffer.");
    }
    if (owners.has(bytes.buffer))
      throw new KeyframeBufferError("owned", "This buffer already has an owner.");
    return new KeyframeBuffer(bytes.buffer, options.transfer !== "never");
  }

  get byteLength(): number {
    return this.#buffer?.byteLength ?? 0;
  }
  get pendingBytes(): number {
    return this.#loan ? this.byteLength : 0;
  }
  get released(): boolean {
    return this.#buffer === undefined;
  }
  get transferAvailable(): boolean {
    return this.#allowTransfer && typeof this.#buffer?.transfer === "function";
  }

  #idle(): TransferBuffer {
    if (this.#loan) throw new KeyframeBufferError("busy", "A state buffer loan is still active.");
    if (!this.#buffer) throw new KeyframeBufferError("closed", "The state buffer is released.");
    if (this.#buffer.byteLength === 0)
      throw new KeyframeBufferError("invalid", "The owner lost its state buffer.");
    return this.#buffer;
  }

  async use<T>(
    kind: KeyframeLoan,
    operation: (bytes: Uint8Array<ArrayBuffer>) => T | Promise<T>,
  ): Promise<T> {
    if (!["read", "write", "display"].includes(kind))
      throw new KeyframeBufferError("invalid", "Unknown state buffer loan.");
    const buffer = this.#idle();
    this.#loan = kind;
    try {
      return await operation(new Uint8Array(buffer));
    } finally {
      this.#loan = undefined;
    }
  }

  /** Call only after the use() promise settles. Without transfer, this drops the
   * owner reference and makes no claim about when the engine frees the bytes. */
  release(): BufferRelease {
    if (this.#loan) throw new KeyframeBufferError("busy", "A state buffer loan is still active.");
    if (!this.#buffer) return { alreadyReleased: true, detached: false, releasedBytes: 0 };
    const buffer = this.#idle(),
      releasedBytes = buffer.byteLength;
    let detached = false;
    if (this.transferAvailable) {
      buffer.transfer?.(0);
      detached = true;
    }
    this.#buffer = undefined;
    return { alreadyReleased: false, detached, releasedBytes };
  }

  /** Retain the prefix and zero-fill growth. This is never called during a loan.
   * The no-transfer fallback can briefly own both old and new byte areas. */
  reuse(byteLength: number): void {
    validLength(byteLength);
    const previous = this.#idle();
    const transfer = this.#allowTransfer ? previous.transfer : undefined;
    let next: ArrayBuffer;
    if (typeof transfer === "function") next = transfer.call(previous, byteLength);
    else {
      next = new ArrayBuffer(byteLength);
      new Uint8Array(next).set(
        new Uint8Array(previous, 0, Math.min(previous.byteLength, byteLength)),
      );
    }
    owners.add(next);
    this.#buffer = next;
  }
}
