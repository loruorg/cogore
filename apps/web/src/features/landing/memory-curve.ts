import { createScheduler, day } from "@cogore/study/review";

/**
 * Build only. How likely a learner remembers one card over 120 days, from the scheduler that
 * review uses: once with each review on its day, and once with no review after the first.
 */
const days = 120;
const width = 640;
const height = 500;
const start = Date.UTC(2026, 0, 1, 9);

export interface MemoryCurve {
  svg: string;
  /** Days on which the card came back. */
  reviews: number[];
  /** The chance to remember it on day 120 without a review, 0 to 1. */
  forgotten: number;
}

export async function memoryCurve(): Promise<MemoryCurve> {
  const scheduler = await createScheduler();
  // The first study day: the card is seen until its first interval is in days.
  let schedule = scheduler.rate("home", null, 3, start);
  while (Date.parse(schedule.due) - start < day / 2)
    schedule = scheduler.rate("home", schedule, 3, Date.parse(schedule.due));
  const alone = schedule;
  const x = (at: number) => ((at - start) / day / days) * width;
  // The scale starts at 70 percent, so the drop between two reviews shows.
  const y = (recall: number) => height - Math.max(0, (recall - 0.7) / 0.3) * height;
  const point = (at: number, recall: number) => `${x(at).toFixed(1)} ${y(recall).toFixed(1)}`;
  const end = start + days * day;
  const line = (from: number, to: number, recall: (at: number) => number) => {
    // A memory falls fastest at first, so the first days have the most points.
    const count = 28;
    return Array.from({ length: count + 1 }, (_, index) => {
      const at = from + (to - from) * (index / count) ** 2;
      return point(at, recall(at));
    }).join("L");
  };
  const reviews: number[] = [];
  const falls: { from: number; to: number; path: string; low: number }[] = [];
  let from = Date.parse(schedule.last);
  while (from < end) {
    const now = schedule;
    const due = Math.min(end, Date.parse(now.due));
    const recall = (at: number) => scheduler.recall(now, at);
    falls.push({ from, to: due, path: line(from, due, recall), low: recall(due) });
    if (due >= end) break;
    reviews.push(Math.round((due - start) / day));
    schedule = scheduler.rate("home", now, 3, due);
    from = due;
  }
  const lone = line(Date.parse(alone.last), end, (at) => scheduler.recall(alone, at));

  // The curve draws itself in the order of the days. A longer interval takes more time, but
  // less than its share, so that the first days are not a blink.
  const parts: string[] = [];
  const pace: [number, number][] = [[0, 0]];
  let clock = 0;
  const step = (kind: string, seconds: number, shape: (style: string) => string) => {
    parts.push(shape(`class="${kind}" style="--at:${clock.toFixed(2)}s;--for:${seconds}s"`));
    clock += seconds;
  };
  falls.forEach(({ from, to, path, low }, index) => {
    const last = index === falls.length - 1;
    const seconds = last ? 0.3 : 0.45 + 0.19 * Math.sqrt((to - from) / day);
    step(
      "memory-fall",
      Number(seconds.toFixed(2)),
      (style) => `<path ${style} pathLength="1" d="M${path}"/>`,
    );
    pace.push([clock, x(to) / width]);
    if (last) return;
    step(
      "memory-lift",
      0.3,
      (style) => `<path ${style} pathLength="1" d="M${point(to, low)}L${point(to, 1)}"/>`,
    );
    step(
      "memory-dot",
      0.25,
      (style) => `<circle ${style} cx="${x(to).toFixed(1)}" cy="0" r="11"/>`,
    );
    pace.push([clock, x(to) / width]);
  });
  const timing = pace
    .map(([at, share]) => `${share.toFixed(4)} ${((100 * at) / clock).toFixed(1)}%`)
    .join(",");
  return {
    svg:
      `<svg class="memory" data-memory viewBox="-6 -14 ${width + 12} ${height + 20}" aria-hidden="true" focusable="false">` +
      `<defs><clipPath id="memory-past"><rect class="memory-past" x="-6" y="-14" width="${width + 12}" height="${height + 20}" style="--for:${clock.toFixed(2)}s;--pace:linear(${timing})"/></clipPath></defs>` +
      `<g clip-path="url(#memory-past)"><path class="memory-alone" d="M${lone}"/></g>` +
      `${parts.join("")}</svg>`,
    reviews,
    forgotten: scheduler.recall(alone, end),
  };
}
