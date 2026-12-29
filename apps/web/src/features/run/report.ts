import { feedback } from "../../lib/feedback";
import { faults, lessonOf } from "./incidents";
import { bestLoss, day, duration, frame, play, type Run, windowMinutes } from "./model";
import { saveCard } from "./plot";
import { encode } from "./replay";
import { dollars, number, percent, type Text, timestamp } from "./words";

export function summary(t: Text, run: Run) {
  const m = frame(run, duration);
  return t("run.summary", {
    day: day(duration),
    useful: percent(m.share),
    waste: number(m.wasted / 100),
    loss: m.loss.toFixed(3),
  });
}
export function takeover(run: Run, minute: number) {
  const moves = run.events.flatMap((e) =>
    e.kind === "alarm" && (e.at + e.move.delay < minute || e.at + windowMinutes <= minute)
      ? [e.move]
      : [],
  );
  return play(run.seed, run.plan, moves);
}
/** Ignore automatic restarts and repairs the player already got right. */
export function retryPoint(run: Run) {
  return run.events
    .filter((event) => event.kind === "alarm" && event.action !== faults[event.cause].repair)
    .sort((a, b) => b.waste - a.waste)[0];
}
export function report(root: HTMLElement, t: Text, run: Run) {
  const m = frame(run, duration);
  const best = bestLoss(run.seed);
  const stats = {
    final: m.loss.toFixed(3),
    best: best.toFixed(3),
    useful: `${percent(m.share)}%`,
    spent: dollars(t, m.burned),
    waste: dollars(t, m.wasted),
    tokens: t("run.billions", { n: number(m.tokens / 1e9) }),
  };
  for (const [name, value] of Object.entries(stats)) {
    const field = root.querySelector<HTMLElement>(`[data-stat="${name}"]`);
    if (field) field.textContent = value;
  }
  const log = root.querySelector("[data-log]");
  log?.replaceChildren();
  for (const e of run.events) {
    const row = document.createElement("li");
    const link = document.createElement("a");
    const time = document.createElement("time");
    const choice = document.createElement("strong");
    const cost = document.createElement("small");
    const trip = e.kind === "trip";
    const lesson = trip ? "goodput-and-failure-math" : lessonOf(e.cause);
    const cause = trip ? t("run.cause.trip", { n: e.node }) : t(`run.cause.${e.cause}`);
    const wrong = !trip && faults[e.cause].repair !== e.action;
    time.textContent = timestamp(t, e.at);
    time.dataset.mark = trip ? "trip" : wrong ? "miss" : "hit";
    link.href = `/lessons/${lesson}`;
    link.textContent = cause;
    link.setAttribute("aria-label", t("run.lesson", { cause }));
    choice.textContent = trip ? t("run.auto") : t(`run.action.${e.action}`);
    if (wrong) choice.textContent += ` → ${t(`run.action.${faults[e.cause].repair}`)}`;
    cost.textContent = t("run.eventCost", { amount: dollars(t, e.waste) });
    cost.append(
      document.createElement("br"),
      t("run.impact", { stop: e.minutes, lost: number(e.lost) }),
    );
    row.append(time, choice, link, cost);
    log?.append(row);
  }
}

export function shareControls(root: HTMLElement, t: Text, getRun: () => Run) {
  const message = root.querySelector<HTMLElement>("[data-message]");
  const copy = root.querySelector<HTMLTextAreaElement>("[data-copy]");
  if (!copy || !message) return;
  root.querySelector("[data-share]")?.addEventListener("click", async () => {
    feedback("tap");
    const run = getRun();
    const text = `${summary(t, run)}\n${location.origin}/run?r=${encode(run)}`;
    try {
      await navigator.clipboard.writeText(text);
      message.textContent = t("run.copied");
      copy.hidden = true;
    } catch {
      message.textContent = t("run.manual");
      copy.value = text;
      copy.hidden = false;
      copy.select();
    }
  });
  root.querySelector("[data-png]")?.addEventListener("click", () => {
    feedback("tap");
    message.textContent = saveCard(getRun(), t) ? "" : t("run.failed");
  });
}
