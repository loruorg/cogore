// One stream. The CPU can queue one batch ahead with an unresolved input token.
// A queued launch cannot be cancelled. Flush only discards the extra output.
export const cpuMs = 4,
  gpuMs = 8;
export function schedule(overlap: number, flush: boolean) {
  const gap = cpuMs - overlap;
  const period = gpuMs + gap;
  const slots = Array.from({ length: overlap > 0 ? 4 : 3 }, (_, i) => {
    const cpu = i * period;
    const gpu = cpu + cpuMs;
    return { cpu, gpu, end: gpu + gpuMs, placeholder: i > 0 && overlap > 0 };
  });
  const stop = 2 * period + cpuMs + gpuMs;
  const extra = slots.length - 3;
  return { gap, slots, stop, end: stop + extra * period, leak: extra && !flush ? 1 : 0 };
}
