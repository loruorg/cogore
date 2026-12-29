export const initial = { prefill: 2, bandwidth: 16 };
export const gpus = 8;
export const kvBytes = 4096 * 128 * 1024;
export const load = 20;
const prefillMs = 120,
  decodeMs = 200;
export const count = 40;

/** One GPU per request, one shared link. All requests are equal and arrive 50 ms apart. */
export function serve({ prefill, bandwidth }: typeof initial) {
  const decode = gpus - prefill;
  const transferMs = kvBytes / (bandwidth * 1e6);
  const capacities = [(prefill * 1000) / prefillMs, 1000 / transferMs, (decode * 1000) / decodeMs];
  const capacity = Math.min(...capacities);
  const bottleneck = ["Prefill", "Link", "Decode"][capacities.indexOf(capacity)];
  const ready: number[] = [];
  const sent: number[] = [];
  const done: number[] = [];
  for (let i = 0; i < count; i++) {
    ready.push(Math.max((i * 1000) / load, ready[i - prefill] ?? 0) + prefillMs);
    sent.push(Math.max(ready[i] ?? 0, sent[i - 1] ?? 0) + transferMs);
    done.push(Math.max(sent[i] ?? 0, done[i - decode] ?? 0) + decodeMs);
  }
  const latency = (done.at(-1) ?? 0) - ((count - 1) * 1000) / load;
  return {
    decode,
    transferMs,
    capacity,
    bottleneck,
    latency,
    wait: Math.max(0, latency - prefillMs - transferMs - decodeMs),
  };
}
