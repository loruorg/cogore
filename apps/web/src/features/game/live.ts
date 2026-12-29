import { feedback } from "../../lib/feedback";
import { fill } from "../../lib/fill";
import { soundOn } from "../../lib/sound";
import type { GameSnapshot, Reward } from "../../state/game";

/**
 * The header chip and the short notes about what the learner earned. A page with its own
 * finish screen sets `data-game-own` on the root element: the chip then only counts.
 */
const hintKey = "cogore:game-chip";
type Words = Record<
  | "firstLesson"
  | "weekDone"
  | "streak"
  | "streakOne"
  | "streakNone"
  | "goalOf"
  | "goalDone"
  | "level"
  | "chestOpen",
  string
>;
const calm = () =>
  matchMedia("(prefers-reduced-motion: reduce)").matches ||
  document.documentElement.dataset.reducedMotion === "true";
const quiet = () => document.documentElement.hasAttribute("data-quiet");

export function startGame(chip: HTMLButtonElement) {
  const words = JSON.parse(chip.dataset.words ?? "{}") as Words;
  const streakText = (days: number) =>
    days === 0
      ? words.streakNone
      : days === 1
        ? words.streakOne
        : fill(words.streak, { count: days });

  const draw = (game: GameSnapshot) => {
    if (!game.ready) return;
    if (!game.total.xp && !game.total.answers) {
      chip.hidden = true;
      try {
        localStorage.removeItem(hintKey);
      } catch {
        // A blocked store has no preview to clear.
      }
      return;
    }
    const share = Math.min(100, Math.round((game.today.xp / game.goal) * 100));
    const lit = game.streak.today;
    chip.hidden = false;
    chip.style.setProperty("--fill", String(share));
    chip.toggleAttribute("data-empty", !share);
    chip.toggleAttribute("data-lit", lit);
    chip.setAttribute(
      "aria-label",
      `${streakText(game.streak.days)}. ${fill(words.goalOf, { now: game.today.xp, goal: game.goal })}`,
    );
    const number = chip.querySelector("b");
    if (number) number.textContent = String(game.streak.days);
    try {
      if (localStorage.getItem("cogore:signed-in")) localStorage.removeItem(hintKey);
      else
        localStorage.setItem(
          hintKey,
          JSON.stringify({ v: 2, day: game.day, fill: share, lit, streak: game.streak.days }),
        );
    } catch {
      // Without storage the chip appears a moment later on the next page.
    }
  };

  let current: HTMLElement | undefined;
  let timer: number | undefined;
  const skip = () => {
    current?.remove();
    current = undefined;
    clearTimeout(timer);
  };
  for (const event of ["pointerdown", "keydown", "wheel", "touchstart"])
    document.addEventListener(event, skip, { capture: true, passive: true });

  const note = (text: string, name: "streak" | "chest" | "level" | "finish") => {
    feedback(name);
    const line = document.createElement("p");
    line.className = "game-note game-part";
    line.setAttribute("role", "status");
    line.textContent = text;
    document.body.append(line);
    current = line;
    timer = window.setTimeout(skip, 1400);
  };
  const gain = (xp: number) => {
    if (calm() || chip.hidden || xp <= 0) return;
    const flight = document.createElement("span");
    flight.className = "game-gain game-part";
    flight.setAttribute("aria-hidden", "true");
    flight.textContent = `+${xp}`;
    chip.append(flight);
    current = flight;
    timer = window.setTimeout(skip, 1100);
  };

  document.addEventListener("cogore:reward", (event) => {
    const { xp, before, after, goal, streak, level, chest } = (event as CustomEvent<Reward>).detail;
    draw(after);
    skip();
    if (xp <= 0 || quiet() || document.documentElement.hasAttribute("data-game-own")) return;
    if (!before.calendar.week.reached && after.calendar.week.reached)
      note(words.weekDone, "finish");
    else if (!before.total.lessons && after.total.lessons) note(words.firstLesson, "finish");
    else if (level) note(fill(words.level, { level: after.level.level }), "level");
    else if (chest) note(words.chestOpen, "chest");
    else if (goal) note(words.goalDone, "finish");
    else if (streak && after.streak.days > 1) note(streakText(after.streak.days), "streak");
    else gain(xp);
  });
  document.addEventListener("cogore:sound", () => chip.toggleAttribute("data-muted", !soundOn()));

  // Read saved progress for a returning learner. Home also needs it to choose the next step.
  const load = async () => {
    const { loadGame, subscribeGame, gameSnapshot } = await import("../../state/game");
    draw(await loadGame());
    subscribeGame(() => draw(gameSnapshot()));
  };
  if (chip.hasAttribute("data-load") || document.querySelector("[data-study-hero]")) {
    const idle = window.requestIdleCallback as typeof window.requestIdleCallback | undefined;
    if (idle) idle(() => void load().catch(() => {}), { timeout: 1500 });
    else setTimeout(() => void load().catch(() => {}), 400);
  }
  chip.addEventListener("click", async () => {
    const { openGamePanel } = await import("./panel");
    openGamePanel();
  });
}
