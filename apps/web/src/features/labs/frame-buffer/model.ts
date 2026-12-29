export const duration = 1200;
export const period = 40;
export type Frame = { id: number; capture: number };
// A live camera produces 25 frames/s. In wait mode the decoder holds the
// pending frame and only starts a new capture after it can write that frame.
export function replay(ms: number, capacity: number, policy: number, until = duration) {
  const queue: Frame[] = [];
  let next = 0,
    finish = Infinity,
    drops = 0,
    count = 0,
    done = 0;
  let blocked: Frame | undefined, working: Frame | undefined, result: Frame | undefined;

  function start(time: number) {
    if (working || !queue.length) return;
    working = queue.shift();
    finish = time + ms;
  }
  while (Math.min(next, finish) <= until) {
    const now = Math.min(next, finish);
    // A worker can take a queued frame at the same instant the camera writes.
    if (finish === now && working) {
      result = working;

      done++;
      working = undefined;
      finish = Infinity;
      start(now);
      if (blocked) {
        queue.push(blocked);
        blocked = undefined;
        next = now + period;
      }
    }
    if (next === now) {
      const frame = { id: ++count, capture: now };
      next += period;
      if (queue.length < capacity) queue.push(frame);
      else if (policy === 0) {
        blocked = frame;
        next = Infinity;
      } else {
        drops++;
        if (policy === 1) {
          queue.shift();
          queue.push(frame);
        }
      }
      start(now);
    }
  }
  return {
    queue,
    blocked,
    working,
    result,
    drops,
    count,
    done,
    latency: result ? until - result.capture : 0,
  };
}
