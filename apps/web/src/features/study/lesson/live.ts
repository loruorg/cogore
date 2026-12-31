import { copyText } from "../../../lib/clipboard";
import { feedback } from "../../../lib/feedback";
import { reducedMotion } from "../../../state/motion";
import {
  finishLesson,
  type LessonStatus,
  loadStudy,
  openLesson,
  type StudySnapshot,
  subscribeStudy,
} from "../../../state/study";
import { currentPath } from "../path/current";
import { startCards } from "./cards";
import { type Onward, pickNext } from "./next";
import { startPlace } from "./place";
import { startScrollers } from "./scrollers";

/** The parts of a lesson page that need the browser: state, the next step, copy and the rail. */
export function startLesson(root: HTMLElement) {
  const id = root.dataset.lesson ?? "";
  const options = JSON.parse(
    document.getElementById("lesson-next")?.textContent ?? "[]",
  ) as Onward[];
  const link = root.querySelector<HTMLAnchorElement>("[data-finish-link]");
  const test = root.querySelector<HTMLElement>("[data-lesson-test]");
  const plain = test?.innerHTML ?? "";

  const draw = (study: StudySnapshot) => {
    const done = (key: string) => {
      const [kind, name = ""] = key.split(":");
      const status: LessonStatus | undefined =
        kind === "lesson" ? study.lessons.get(name)?.status : undefined;
      return status ? status === "done" || status === "skipped" : study.steps.has(key);
    };
    const current = currentPath();
    const next = pickNext(options, current, done);
    if (link && next) {
      link.href = next.href;
      const title = root.querySelector("[data-next-title]");
      if (title) title.textContent = next.title;
      const path = root.querySelector<HTMLAnchorElement>("[data-path-link]");
      if (path) {
        path.href = next.back;
        const text = next.back.startsWith("/courses/")
          ? path.dataset.courseLabel
          : path.dataset.pathLabel;
        if (text) path.textContent = text;
      }
    }
    const status = study.lessons.get(id)?.status;
    root.dataset.status = status ?? "open";
    if (!test) return;
    if (status === "done" || status === "skipped") {
      const text = document.createElement("span");
      text.textContent = (status === "done" ? test.dataset.done : test.dataset.skipped) ?? "";
      const back = document.createElement("button");
      back.type = "button";
      back.className = "btn btn-secondary";
      back.textContent = root.dataset.takeBack ?? "";
      back.addEventListener("click", () => void openLesson(id));
      test.replaceChildren(back, text);
    } else {
      if (test.querySelector("button")) test.innerHTML = plain;
      const entry = test.querySelector("a");
      const active = options.find(({ path }) => path === current);
      if (entry && active) entry.href = `${active.href}/test?lesson=${id}`;
    }
  };
  void loadStudy().then(draw);
  subscribeStudy(() => void loadStudy().then(draw));

  const end = root.querySelector("[data-end]");
  let leaving = false;
  // Back brings the page from the cache as it was left.
  addEventListener("pageshow", () => {
    leaving = false;
  });
  link?.addEventListener("click", async (event) => {
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.button) {
      void finishLesson(id);
      return;
    }
    // The write must end before the page goes away, and the learner sees the stone light up.
    event.preventDefault();
    if (leaving) return;
    leaving = true;
    feedback("done");
    end?.setAttribute("data-lit", "");
    await Promise.all([
      finishLesson(id).catch(() => {}),
      reducedMotion.value ? undefined : new Promise((resolve) => setTimeout(resolve, 520)),
    ]);
    location.assign(link.href);
  });

  for (const button of root.querySelectorAll<HTMLButtonElement>("[data-copy]")) {
    const label = button.textContent;
    button.addEventListener("click", async () => {
      const text = button.closest("[data-code]")?.querySelector("pre")?.textContent ?? "";
      try {
        await copyText(text);
      } catch {
        return;
      }
      button.textContent = button.dataset.copied ?? label;
      setTimeout(() => {
        button.textContent = label;
      }, 1600);
    });
  }

  // A step that opens can push the key of the next one under the edge of the screen.
  for (const step of root.querySelectorAll<HTMLDetailsElement>(".lesson-steps > details"))
    step.addEventListener("toggle", () => {
      const next = step.nextElementSibling?.querySelector("summary");
      if (!step.open || !next) return;
      const room = next.getBoundingClientRect().bottom - step.getBoundingClientRect().top;
      if (room < innerHeight - 120)
        next.scrollIntoView({
          block: "nearest",
          behavior: reducedMotion.value ? "auto" : "smooth",
        });
    });
  const deck = root.querySelector<HTMLElement>("[data-deck]");
  const bar = root.querySelector<HTMLElement>("[data-deck-bar]");
  if (deck && bar) startCards(deck, bar);
  startPlace(root);
  startScrollers(root);
}
