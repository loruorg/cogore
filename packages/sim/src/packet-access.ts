/** The WASM packet area is shared by live output and historical reads. A
 * publish timer must not copy it during an async native operation. */
export class PacketAccess {
  readonly #ready: () => void;
  #writing = false;

  constructor(ready: () => void) {
    this.#ready = ready;
  }

  get writing(): boolean {
    return this.#writing;
  }

  async write<T>(operation: () => T | Promise<T>): Promise<T> {
    if (this.#writing) throw new Error("The native packet already has a writer.");
    this.#writing = true;
    try {
      return await operation();
    } finally {
      this.#writing = false;
      this.#ready();
    }
  }
}
