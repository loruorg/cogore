import { feedback } from "../../../lib/feedback";
import { fill } from "../../../lib/fill";
import { loadStudy, progressOf, type StudySnapshot, subscribeStudy } from "../../../state/study";
import { choosePath } from "./current";
import { time, toStep } from "./live";

type Words = Record<
  "hours" | "minutes" | "hoursMinutes" | "steps" | "remaining" | "complete" | "done" | "resume",
  string
>;

export function startRole(root: HTMLElement) {
  const id = root.dataset.role ?? "";
  const words = JSON.parse(root.dataset.words ?? "{}") as Words;
  const stages = [...root.querySelectorAll<HTMLElement>("[data-stage]")].map((row) => {
    const steps = JSON.parse(row.dataset.steps ?? "[]") as [string, number][];
    const tally = row.querySelector<HTMLElement>("[data-tally]");
    const action = row.querySelector<HTMLElement>("[data-action]");
    return {
      row,
      id: row.dataset.stage ?? "",
      tally,
      initial: tally?.textContent,
      action,
      start: action?.textContent,
      entries: steps.map(([key, minutes]) => ({ step: toStep(key), minutes })),
    };
  });
  const shape = {
    id,
    modules: stages.map(({ id, entries }) => ({ id, steps: entries.map(({ step }) => step) })),
  };
  const minutes = new Map(
    stages.flatMap(({ entries }) => entries.map(({ step, minutes }) => [step, minutes] as const)),
  );
  const meters = root.querySelectorAll<HTMLElement>(".path-meter > span > span");
  const total = root.querySelector<HTMLElement>("[data-total]");
  const initial = total?.textContent;
  const label = root.querySelector<HTMLElement>("[data-percent]");
  const review = root.querySelector<HTMLElement>(".path-review");
  const error = root.querySelector<HTMLElement>("[data-error]");
  let first = true;
  const draw = (study: StudySnapshot) => {
    const progress = progressOf(shape, (step) => minutes.get(step) ?? 0, study);
    const done = progress.done + progress.skipped;
    if (error) error.hidden = true;
    if (review) review.hidden = !!progress.next;
    if (label) label.textContent = done ? `${Math.floor((100 * done) / progress.total)}%` : "";
    if (total)
      total.textContent = !progress.next
        ? words.complete
        : done
          ? [
              fill(words.steps, { done, count: progress.total }),
              fill(words.remaining, { time: time(progress.minutesLeft, words) }),
            ].join(" · ")
          : (initial ?? "");
    for (const [index, stage] of stages.entries()) {
      const block = progress.modules[index];
      if (!block) continue;
      const current = progress.next?.module === stage.id;
      const count = block.done + block.skipped;
      const { row, action, tally } = stage;
      row.toggleAttribute("data-next", current);
      if (current) row.setAttribute("aria-current", "step");
      else row.removeAttribute("aria-current");
      row.dataset.status = block.status;
      if (tally)
        tally.textContent =
          count === block.total
            ? words.done
            : count
              ? fill(words.steps, { done: count, count: block.total })
              : (stage.initial ?? "");
      if (action) action.textContent = count ? words.resume : (stage.start ?? "");
      meters[index]?.style.setProperty("width", `${(100 * count) / block.total}%`);
      if (
        first &&
        current &&
        done &&
        !location.hash &&
        scrollY === 0 &&
        row.getBoundingClientRect().bottom > innerHeight
      )
        row.scrollIntoView({ block: "center" });
    }
    first = false;
  };
  const update = () =>
    void loadStudy()
      .then(draw)
      .catch(() => {
        if (error) error.hidden = false;
      });
  update();
  subscribeStudy(update);
  window.addEventListener("pageshow", (event) => {
    if (event.persisted) update();
  });
  root.addEventListener("click", (event) => {
    if ((event.target as Element).closest("a[href]")) {
      choosePath(id);
      feedback("tap");
    }
  });
}
