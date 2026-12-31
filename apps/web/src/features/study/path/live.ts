import {
  lessonDepths,
  type PathShape,
  type SkipReason,
  type Step,
  type StepKind,
  stepOf,
  stepParts,
} from "@cogore/study";
import { fill } from "../../../lib/fill";
import {
  loadStudy,
  openLesson,
  progressOf,
  readAnswers,
  type StudySnapshot,
  saveRows,
  stepStatus,
  studyOwner,
  subscribeStudy,
} from "../../../state/study";
import { studyDb } from "../../../state/study-db";
import type { CardRow } from "../../../state/study-review";
import { choosePath, currentPath } from "./current";
import { arrive, closeDetails, lightTrail, linkMeter } from "./trail";

interface Words {
  hours: string;
  minutes: string;
  hoursMinutes: string;
  start: string;
  continue: string;
  steps: string;
  remaining: string;
  complete: string;
  chest: string;
  chestGoal: string;
  chestSkipped: string;
  loadFailed: string;
  saveFailed: string;
  chestSkip: string;
  done: string;
  read: string;
  practiced: string;
  kept: string;
  proved: string;
  skipped: string;
  reopened: string;
  because: { answers: string; neededBy: string; related: string; self: string };
  studyAnyway: string;
}
export function toStep(key: string): Step {
  const [kind, id] = key.split(":") as [StepKind, string];
  return stepOf({ kind, id });
}

/** The same rule as format.ts, with the words that the server put in the page. */
export function time(minutes: number, words: Pick<Words, "hours" | "minutes" | "hoursMinutes">) {
  if (minutes >= 600) return fill(words.hours, { hours: Math.round(minutes / 60) });
  const hours = Math.floor(minutes / 60);
  const rest = Math.round(minutes % 60);
  if (!hours) return fill(words.minutes, { minutes: rest });
  return fill(rest ? words.hoursMinutes : words.hours, { hours, minutes: rest });
}

function reasonText(reason: SkipReason | undefined, words: Words, titles: Map<string, string>) {
  if (reason?.kind === "answers")
    return fill(words.because.answers, { right: reason.right, asked: reason.asked });
  if (reason?.kind === "needed-by") {
    const names = reason.lessons.map((id) => titles.get(id)).filter(Boolean);
    return names.length === reason.lessons.length && names.length
      ? fill(words.because.neededBy, { lessons: names.join(", ") })
      : words.because.related;
  }
  return words.because.self;
}

const get = <T extends HTMLElement = HTMLElement>(from: ParentNode, selector: string) =>
  from.querySelector<T>(selector) as T;

function follow(root: HTMLElement, sections: HTMLElement[]) {
  let current: HTMLElement | undefined;
  const shown = new Set<Element>();
  // Only the first chapter on screen needs a return control.
  const chapters = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) shown.add(entry.target);
        else shown.delete(entry.target);
      }
      const active = sections.find((section) => shown.has(section));
      for (const section of sections) section.toggleAttribute("data-view", section === active);
    },
    { rootMargin: "-145px 0px 0px" },
  );
  for (const section of sections) chapters.observe(section);
  const watch = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (entry.target !== current) continue;
        const visible = entry.intersectionRatio >= 0.45;
        entry.target.toggleAttribute("data-visible", visible);
        root.toggleAttribute("data-away", !visible);
        root.toggleAttribute("data-down", entry.boundingClientRect.top > 145);
      }
    },
    { rootMargin: "-145px 0px -36px", threshold: [0, 0.45] },
  );
  root.addEventListener("click", (event) => {
    if (!current || !(event.target as Element).closest(".path-return")) return;
    const details = current.querySelector("details");
    if (details) details.open = true;
    current.scrollIntoView({ block: "center" });
    get(current, ".step-main").focus({ preventScroll: true });
  });
  return (row: HTMLElement | undefined) => {
    if (row === current) return;
    watch.disconnect();
    current?.removeAttribute("data-visible");
    current = row;
    root.removeAttribute("data-away");
    if (row) watch.observe(row);
  };
}

export function startPath(root: HTMLElement) {
  const { id, parents, words } = JSON.parse(get(root, "#path-data").textContent ?? "{}") as {
    id: string;
    parents: string[];
    words: Words;
  };
  const sections = [...root.querySelectorAll<HTMLElement>("[data-module]")];
  const track = follow(root, sections);
  const chests = new IntersectionObserver((entries) => {
    for (const entry of entries)
      if (entry.isIntersecting) {
        entry.target.setAttribute("data-reached", "");
        chests.unobserve(entry.target);
      }
  });
  for (const end of root.querySelectorAll(".module-end")) chests.observe(end);
  const places = root.querySelectorAll<HTMLElement>("[data-place]");
  const bars = linkMeter(root, sections);
  const titles = new Map<string, string>();
  const minutes = new Map<Step, number>();
  const modules = sections.map((section) => {
    const rows = [...section.querySelectorAll<HTMLElement>("li[data-step]")].map((row) => {
      const step = toStep(row.dataset.step ?? "");
      const [kind, name] = stepParts(step);
      const title = get(row, ".step-title").textContent ?? "";
      if (kind === "lesson") titles.set(name, title);
      minutes.set(step, Number(row.dataset.minutes));
      return { row, step, title, name, kind };
    });
    return { section, rows, id: section.dataset.module ?? "" };
  });
  const shape: PathShape = {
    id,
    modules: modules.map(({ id, rows }) => ({ id, steps: rows.map((item) => item.step) })),
  };
  const trail = modules.flatMap(({ rows }) => rows.map(({ row }) => row));
  const total = get(root, "[data-total]");
  const initial = total.textContent;
  const directory = get<HTMLDetailsElement>(root, ".path-directory");
  const error = get(root, ".path-error");

  const restore = async (button: HTMLElement, section: HTMLElement) => {
    error.hidden = true;
    const rows = button.hasAttribute("data-restore")
      ? [...section.querySelectorAll<HTMLElement>('li[data-status="skipped"]')]
      : [button.closest("li") as HTMLElement];
    const names = rows.map((row) => (row.dataset.step ?? "").slice(7));
    try {
      if (names.length === 1 && names[0]) await openLesson(names[0]);
      else if (names.length) {
        const value = { status: "open", at: new Date().toISOString() };
        await saveRows(names.map((key) => ({ kind: "lesson", key, value })));
      }
      if (rows[0]) get(rows[0], ".step-toggle").focus();
    } catch {
      error.textContent = words.saveFailed;
      error.hidden = false;
    }
  };

  let first = true;
  let present: HTMLElement | undefined;
  let revision = 0;
  const draw = async (study: StudySnapshot) => {
    const version = ++revision;
    // Read the saved schedules without loading the scheduler on a path page.
    const [answers, cardRows] = await Promise.all([
      readAnswers(),
      studyDb().then((db) => db.list(studyOwner(), "card")),
    ]);
    if (version !== revision) return;
    const cards = new Map(cardRows.map((row) => [row.key, row.value as CardRow]));
    const depths = lessonDepths(study.lessons, answers, cards);
    const progress = progressOf(shape, (step) => minutes.get(step) ?? 0, study);
    const done = progress.done + progress.skipped;
    const started = done > 0;
    const percent = Math.floor((100 * done) / progress.total);
    total.textContent = !progress.next
      ? words.complete
      : started
        ? [
            fill(words.steps, { done, count: progress.total }),
            fill(words.remaining, { time: time(progress.minutesLeft, words) }),
          ].join(" · ")
        : initial;
    get(root, "[data-percent]").textContent = started ? `${percent}%` : "";
    get(root, ".path-review").hidden = !!progress.next;
    let current: HTMLElement | undefined;
    let fresh: HTMLElement | undefined;
    for (const [index, { section, rows, id }] of modules.entries()) {
      const module = progress.modules[index];
      if (!module) continue;
      const completed = module.done + module.skipped;
      const clear = completed === module.total;
      const earned =
        clear &&
        rows.every(
          ({ kind, name }) =>
            kind !== "lesson" || depths.get(name)?.read || depths.get(name)?.proved,
        );
      const here = progress.next?.module === id;
      section.dataset.status = module.status;
      section.toggleAttribute("data-earned", earned);
      // The chest that was opened last is the one right before the present step.
      if (!current && !here) fresh = earned ? section : undefined;
      section.toggleAttribute("data-here", here);
      get(section, "[data-count]").textContent = fill(words.steps, {
        done: completed,
        count: module.total,
      });
      const place = places[index];
      if (place) {
        place.textContent = `${completed}/${module.total}`;
        place.closest("a")?.toggleAttribute("data-here", here);
      }
      bars[index]?.style.setProperty("--share", `${(100 * completed) / module.total}%`);
      get(section, "[data-restore]").hidden = !module.skipped;
      const test = section.querySelector<HTMLElement>("[data-test]");
      if (test) test.hidden = clear;
      get(section, "[data-chest]").textContent = earned
        ? module.status === "skipped"
          ? words.chestSkipped
          : words.chest
        : clear
          ? words.chestSkip
          : words.chestGoal;

      for (const { row, step, kind, title, name } of rows) {
        const next = progress.next?.step === step;
        const status = stepStatus(step, study);
        const depth = kind === "lesson" ? depths.get(name) : undefined;
        const link = get<HTMLAnchorElement>(row, ".step-main");
        const details = row.querySelector("details");
        if (next) current = row;
        if (details && next !== row.hasAttribute("data-next")) details.open = next;
        row.dataset.status = status;
        row.toggleAttribute("data-next", next);
        row.toggleAttribute("data-proved", !!depth?.proved);
        if (next) row.setAttribute("aria-current", "step");
        else row.removeAttribute("aria-current");
        link.classList.toggle("btn-primary", next);
        link.classList.toggle("btn-secondary", !next);
        link.toggleAttribute("data-go", next);
        get(link, ".sr-only").textContent = next
          ? fill(started ? words.continue : words.start, { title })
          : title;
        const text = get(row, "[data-state-text]");
        text.textContent =
          status === "open"
            ? (text.dataset.time ?? "")
            : depth?.proved
              ? words.proved
              : status === "done" && depth?.read
                ? words.read
                : words[status];
        if (details) {
          const extra = get(row, ".step-depth");
          extra.textContent = [depth?.practiced && words.practiced, depth?.kept && words.kept]
            .filter(Boolean)
            .join(" · ");
          extra.hidden = !extra.textContent;
        }
        const old = row.querySelector(".step-back");
        if (status !== "skipped") old?.remove();
        else {
          const line = old ?? document.createElement("div");
          line.className = "step-back";
          const button = line.querySelector("button") ?? document.createElement("button");
          button.type = "button";
          button.className = "study-link";
          button.textContent = words.studyAnyway;
          line.replaceChildren(reasonText(study.lessons.get(name)?.reason, words, titles), button);
          if (!old) row.append(line);
        }
      }
    }
    for (const { section } of modules) section.toggleAttribute("data-fresh", section === fresh);
    lightTrail(trail, current);
    track(current);
    if (
      first &&
      started &&
      current &&
      !location.hash &&
      scrollY === 0 &&
      current.getBoundingClientRect().bottom > innerHeight
    )
      current.scrollIntoView({ block: "center" });
    if (started && current !== present) arrive(trail, current);
    present = current;
    if (first) requestAnimationFrame(() => root.setAttribute("data-live", ""));
    first = false;
  };
  const update = () =>
    void loadStudy()
      .then(draw)
      .catch(() => {
        error.textContent = words.loadFailed;
        error.hidden = false;
      });
  update();
  subscribeStudy(update);
  window.addEventListener("pageshow", (event) => {
    if (event.persisted) update();
  });

  root.addEventListener("click", (event) => {
    const target = (event.target as Element).closest<HTMLElement>("summary, button, a");
    if (!target) return;
    if (target.matches("a[href^='#']")) directory.open = false;
    else if (target.dataset.parent) choosePath(target.dataset.parent);
    else if (target.matches("a[href]") && !parents.includes(currentPath() ?? "")) choosePath(id);
    if (target.matches("[data-restore], .step-back button")) {
      const section = target.closest<HTMLElement>("[data-module]");
      if (section) void restore(target, section);
    }
  });
  closeDetails(root);
}
