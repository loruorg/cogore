import { type PathShape, stepParts } from "@cogore/study";
import { dayOf } from "@cogore/study/game";
import { messagesFor, type Translate } from "../../lib/i18n-core";
import { type GameSnapshot, loadGame, subscribeGame } from "../../state/game";
import { loadStudy, progressOf, type StudySnapshot, studyOwner } from "../../state/study";
import { studyDb } from "../../state/study-db";
import { type HomeStep, nextAction, readyCards } from "../game/next";
import { weekHtml, weekTitle } from "../game/week";
import { choosePath, currentPath } from "../study/path/current";
import { toStep } from "../study/path/live";

interface StudyHint {
  title: string;
  lead: string;
  href: string;
  label: string;
  facts: string;
}
export const studyHintKey = "cogore:study-home";
export interface HomePath {
  id: string;
  title: string;
  modules: HomeStep[][];
}

function pathHint(
  path: HomePath,
  game: GameSnapshot,
  study: StudySnapshot,
  cards: ReturnType<typeof readyCards>,
  t: Translate,
): StudyHint {
  const steps = path.modules.flat();
  const shape: PathShape = {
    id: path.id,
    modules: path.modules.map((module, index) => ({
      id: String(index),
      steps: module.map(([key]) => toStep(key)),
    })),
  };
  const { done, skipped, total, next } = progressOf(shape, undefined, study);
  const key = next && stepParts(next.step).join(":");
  const action = nextAction(
    steps,
    steps.find(([id]) => id === key),
    study,
    cards,
    t,
  );
  const facts = t(skipped ? "game.pathSkipped" : "game.pathProgress", {
    done: done + skipped,
    count: total,
    skipped,
  });
  let lead = action.lead;
  if (game.calendar.firstDay) {
    const lesson = steps.find(([id]) => {
      const state = id.startsWith("lesson:") && study.lessons.get(id.slice(7));
      return state && state.status === "done" && dayOf(Date.parse(state.at)) === game.day;
    });
    const plan = lesson ? t("game.tomorrow", { title: lesson[2] }) : t("game.firstPlan");
    lead = action.href === "/review" ? plan : `${plan} ${lead}`;
  } else if (game.calendar.returning) {
    lead = `${t("game.welcome")}. ${lead}`;
  }
  return { ...action, title: path.title, lead, facts };
}

async function reviews() {
  const { loadReview, sessionOf } = await import("../review/load");
  const data = await loadReview();
  const now = Date.now();
  return readyCards(sessionOf(data, 0, now), data.items, now);
}

function applyStudyHint(hero: HTMLElement, hint: StudyHint) {
  for (const name of ["title", "lead", "label", "facts"] as const) {
    const element = hero.querySelector(`[data-hero-${name}]`);
    if (element) element.textContent = hint[name];
  }
  hero.querySelector("[data-hero-go]")?.setAttribute("href", hint.href);
  document.documentElement.dataset.homeReturning = "";
}

export async function startStudyHome(hero: HTMLElement) {
  let paths: HomePath[] | undefined;
  let version = 0;
  const update = async () => {
    const token = ++version;
    const owner = studyOwner();
    const [study, game] = await Promise.all([loadStudy(), loadGame()]);
    const started = study.lessons.size || [...study.steps].some((key) => !key.startsWith("level:"));
    // A guest who only studies their own cards also has a next activity.
    const known =
      started || game.total.sessions || (await (await studyDb()).list(owner, "card")).length;
    if (token !== version || owner !== studyOwner()) return;
    if (!known) {
      try {
        localStorage.removeItem(studyHintKey);
      } finally {
        if ("homeReturning" in document.documentElement.dataset) location.reload();
      }
      return;
    }

    // A missing review pack offline must not hide a saved path.
    const [words, cards, routes] = await Promise.all([
      messagesFor(location.pathname),
      reviews().catch(() => null),
      paths ??
        fetch("/study/paths.json")
          .then(async (response) =>
            response.ok ? ((await response.json()) as HomePath[]) : undefined,
          )
          .catch(() => undefined),
    ]);
    if (token !== version || owner !== studyOwner()) return;
    paths = routes;
    const { t, locale } = words;
    const chosen = currentPath();
    const touched = (path: HomePath) =>
      path.modules.some((module) =>
        module.some(([key]) =>
          key.startsWith("lesson:") ? study.lessons.has(key.slice(7)) : study.steps.has(key),
        ),
      );
    const path = paths?.find(({ id }) => id === chosen) ?? paths?.find(touched) ?? paths?.[0];
    let hint: StudyHint;
    if (path && (started || chosen || game.total.sessions || !cards)) {
      if (path.id !== chosen) choosePath(path.id);
      hint = pathHint(path, game, study, cards, t);
    } else if (cards) {
      hint = { ...nextAction([], undefined, study, cards, t), title: t("review.title"), facts: "" };
    } else {
      return;
    }
    applyStudyHint(hero, hint);
    const week = hero.querySelector<HTMLElement>("[data-home-week]");
    if (week) {
      const title = week.querySelector("h2");
      const dates = week.querySelector("[data-home-dates]");
      if (title) title.textContent = weekTitle(game, t);
      if (dates) dates.innerHTML = weekHtml(game, t, locale);
      week.hidden = !game.total.xp && !game.total.answers;
    }
    // Only a guest can reuse the early preview. Never show account data after sign-out.
    if (owner) localStorage.removeItem(studyHintKey);
    else
      localStorage.setItem(studyHintKey, JSON.stringify({ ...hint, v: 2, day: game.day, locale }));
  };
  const run = () => void update().catch(() => {});
  await Promise.all([loadStudy(), loadGame()]);
  subscribeGame(run);
  run();
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) run();
  });
}
