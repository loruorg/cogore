import { feedback } from "../../../lib/feedback";
import { fill } from "../../../lib/fill";
import { loadStudy, progressOf, type StudySnapshot, subscribeStudy } from "../../../state/study";
import { choosePath } from "./current";
import { time, toStep } from "./live";
import { arrive, closeDetails, lightTrail, linkMeter } from "./trail";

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
  const trail = stages.map(({ row }) => row);
  const bars = linkMeter(root, trail);
  const seen = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting } of entries)
      target.toggleAttribute("data-visible", isIntersecting);
  });
  for (const row of trail) seen.observe(row);
  const total = root.querySelector<HTMLElement>("[data-total]");
  const initial = total?.textContent;
  const label = root.querySelector<HTMLElement>("[data-percent]");
  const review = root.querySelector<HTMLElement>(".path-review");
  const error = root.querySelector<HTMLElement>("[data-error]");
  let first = true;
  let present: HTMLElement | undefined;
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
    let next: HTMLElement | undefined;
    for (const [index, stage] of stages.entries()) {
      const block = progress.modules[index];
      if (!block) continue;
      const current = progress.next?.module === stage.id;
      const count = block.done + block.skipped;
      const { row, action, tally } = stage;
      const share = `${(100 * count) / block.total}%`;
      if (current) next = row;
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
      row.style.setProperty("--share", share);
      bars[index]?.style.setProperty("--share", share);
    }
    lightTrail(trail, next);
    if (
      first &&
      next &&
      done &&
      !location.hash &&
      scrollY === 0 &&
      next.getBoundingClientRect().bottom > innerHeight
    )
      next.scrollIntoView({ block: "center" });
    if (done && next !== present) arrive(trail, next);
    present = next;
    if (first) requestAnimationFrame(() => root.setAttribute("data-live", ""));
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
  closeDetails(root);
}
