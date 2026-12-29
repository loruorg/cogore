import { fill } from "../../../lib/fill";
import { loadStudy, progressOf, type StudySnapshot, subscribeStudy } from "../../../state/study";
import { choosePath, currentPath } from "./current";
import { time, toStep } from "./live";

type Words = Record<
  | "hours"
  | "minutes"
  | "hoursMinutes"
  | "steps"
  | "remaining"
  | "complete"
  | "start"
  | "resume"
  | "review",
  string
>;
type StepData = [key: string, minutes: number];

export function startPathList(list: HTMLElement) {
  const words = JSON.parse(list.dataset.words ?? "{}") as Words;
  const rows = [...list.querySelectorAll<HTMLElement>("[data-path-row]")].map((row) => {
    const id = row.dataset.pathRow ?? "";
    const data = JSON.parse(row.dataset.steps ?? "[]") as StepData[];
    const steps = data.map(([key]) => toStep(key));
    const shape = { id, modules: [{ id, steps }] };
    const total = row.querySelector<HTMLElement>("[data-total]");
    const start = row.querySelector<HTMLAnchorElement>("[data-start]");
    const minutes = new Map(steps.map((step, i) => [step, data[i]?.[1] ?? 0]));
    row.addEventListener("click", (event) => {
      if ((event.target as Element).closest("a[href]")) choosePath(id);
    });
    return {
      row,
      shape,
      minutes,
      total,
      initial: total?.textContent ?? "",
      start,
      href: start?.href,
    };
  });
  const draw = (study: StudySnapshot) => {
    const chosen = currentPath();
    const featured = list.hasAttribute("data-secondary")
      ? undefined
      : (rows.find(({ shape }) => shape.id === chosen) ?? rows[0]);
    if (featured && list.querySelector("[data-path-row]") !== featured.row)
      list.prepend(featured.row);
    for (const item of rows) {
      const { row, shape, minutes, total, initial, start, href } = item;
      const progress = progressOf(shape, (step) => minutes.get(step) ?? 0, study);
      row.toggleAttribute("data-featured", item === featured);
      const count = progress.done + progress.skipped;
      const done = !progress.next;
      const percent = Math.floor((count * 100) / progress.total);
      const meter = row.querySelector<HTMLElement>(".paths-meter");
      const bar = meter?.querySelector("span");
      const label = row.querySelector<HTMLElement>("[data-percent]");
      if (meter) meter.hidden = !count;
      if (bar) bar.style.width = `${percent}%`;
      if (label) label.textContent = count ? `${percent}%` : "";
      if (total)
        total.textContent = done
          ? words.complete
          : count
            ? [
                fill(words.steps, { done: count, count: progress.total }),
                fill(words.remaining, { time: time(progress.minutesLeft, words) }),
              ].join(" · ")
            : initial;
      if (item !== featured || !start || !href) continue;
      start.href = done ? "/review" : href;
      const action = start.querySelector("span");
      if (action) action.textContent = done ? words.review : count ? words.resume : words.start;
      const test = row.querySelector<HTMLElement>("[data-test]");
      if (test) test.hidden = done;
    }
  };
  const update = () =>
    void loadStudy()
      .then(draw)
      .catch(() => {
        const error = list.querySelector<HTMLElement>("[data-error]");
        if (error) error.hidden = false;
      });
  update();
  subscribeStudy(update);
  window.addEventListener("pageshow", (event) => {
    if (event.persisted) update();
  });
}
