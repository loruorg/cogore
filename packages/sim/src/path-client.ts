import type { PathPrivateWorker } from "./path-private-types";
/** A private transport interface. The build owns worker construction and authority. */
export interface PathTransport {
  api: PathPrivateWorker;
  terminate(): void;
}
export function createPrivatePathClient(transport: PathTransport): PathPrivateWorker {
  let disposed = false;
  const pending = new Set<(error: Error) => void>();
  function call<T>(operation: () => T | Promise<T>): Promise<T> {
    if (disposed) return Promise.reject(new Error("The Path client is disposed."));
    return new Promise<T>((resolve, reject) => {
      pending.add(reject);
      Promise.resolve()
        .then(() => {
          if (disposed) throw new Error("The Path client is disposed.");
          return operation();
        })
        .then(
          (value) => {
            pending.delete(reject);
            if (!disposed) resolve(value);
          },
          (error) => {
            pending.delete(reject);
            reject(error);
          },
        );
    });
  }
  return {
    load: (id) => call(() => transport.api.load(id)),
    open: (request, set) => call(() => transport.api.open(request, set)),
    run: (request, detail) => call(() => transport.api.run(request, detail)),
    checkBoard: (board) => call(() => transport.api.checkBoard(board)),
    grade: (request, answer) => call(() => transport.api.grade(request, answer)),
    command: (raw) => call(() => transport.api.command(raw)),
    dispose() {
      if (disposed) return;
      disposed = true;
      for (const reject of pending) reject(new Error("The Path client is disposed."));
      pending.clear();
      transport.terminate();
    },
  };
}
