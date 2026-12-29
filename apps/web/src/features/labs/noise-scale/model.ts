export const critical = 256000;
export const minSteps = 1000;
export const minTokens = critical * minSteps;

/** Simple noise-scale model at a fixed target loss. */
export function cost(index: number) {
  const batch = 16000 * 2 ** index;
  const steps = minSteps * (1 + critical / batch);
  const tokens = steps * batch;
  return {
    batch,
    steps,
    tokens,
    stepFactor: steps / minSteps,
    tokenFactor: tokens / minTokens,
    pass: steps <= 2 * minSteps && tokens <= 2 * minTokens,
  };
}
