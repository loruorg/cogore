export const initial = 1024;
export const streams = 32;
export const prompt = 4096;

/** A step costs 4 ms plus 32 microseconds per token. Decode gets one token per stream first. */
export function chunk(prefill: number) {
  const steps = Array.from({ length: Math.ceil(prompt / prefill) }, (_, i) => {
    const size = Math.min(prefill, prompt - i * prefill);
    return { size, ms: 4 + 0.032 * (streams + size) };
  });
  // The last prompt logit gives the first output token.
  const ttft = steps.reduce((sum, step) => sum + step.ms, 0);
  const gap = Math.max(...steps.map((step) => step.ms));
  return { steps, ttft, gap, budget: prefill + streams, pass: ttft <= 185 && gap < 20 };
}
