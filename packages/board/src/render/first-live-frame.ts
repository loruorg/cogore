/** Wait for a complete image and a paint opportunity before optional work starts. */
export function firstLiveFrame(notify: (() => void) | undefined, retry: () => void) {
  let finished = false,
    waiting = false,
    generation = 0,
    frame = 0;
  const reset = () => {
    generation++;
    waiting = false;
    cancelAnimationFrame(frame);
    frame = 0;
  };
  return {
    get needed() {
      return Boolean(notify) && !finished && !waiting;
    },
    offer(current: () => boolean, ready?: () => Promise<void>) {
      if (!notify || finished || waiting) return;
      waiting = true;
      const version = generation;
      const check = () => {
        if (finished || version !== generation) return false;
        if (current()) return true;
        waiting = false;
        retry();
        return false;
      };
      const paint = () => {
        if (!check()) return;
        frame = requestAnimationFrame(() => {
          frame = 0;
          if (!check()) return;
          // One rendering opportunity must separate the image from optional work.
          frame = requestAnimationFrame(() => {
            frame = 0;
            if (!check()) return;
            finished = true;
            waiting = false;
            notify?.();
          });
        });
      };
      if (ready)
        void ready().then(paint, () => {
          if (version !== generation || finished) return;
          waiting = false;
          retry();
        });
      else paint();
    },
    reset,
    dispose() {
      finished = true;
      reset();
    },
  };
}
