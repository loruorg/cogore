import { ExchangeError } from "@cogore/study/exchange";
import type { Reply, Request } from "./worker";

/** A malformed collection cannot stall the review page. */
export function processFile(job: Request) {
  const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
  let timer: number;
  return new Promise<Exclude<Reply, { error: string }>>((resolve, reject) => {
    timer = window.setTimeout(() => reject(new ExchangeError("large")), 45000);
    worker.onerror = () => reject(new ExchangeError("invalid"));
    worker.onmessage = ({ data }: MessageEvent<Reply>) => {
      if ("error" in data) reject(new ExchangeError(data.error));
      else resolve(data);
    };
    worker.postMessage(job);
  }).finally(() => {
    clearTimeout(timer);
    worker.terminate();
  });
}
