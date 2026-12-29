import { chestXp, type DailyGoal, dailyGoals, medalsOf } from "@cogore/study/game";
import { bindSheet, openSheet } from "../../components/sheet-behavior";
import { feedback } from "../../lib/feedback";
import { localeFromPath, messagesFor, type Translate } from "../../lib/i18n-core";
import {
  type GameSnapshot,
  gameSnapshot,
  loadGame,
  setDailyGoal,
  subscribeGame,
} from "../../state/game";
import { loadStudy, studySnapshot } from "../../state/study";
import { medalGlyph } from "./glyphs";
import { monthHtml, saveMonth } from "./month";
import { safe, weekHtml, weekTitle } from "./week";
import "../../styles/sheet.css";

/** The learner's day: goal, streak, quests, level and medals. It opens from the header chip. */
const bar = (now: number, goal: number, label: string) =>
  `<span class="game-bar" role="progressbar" aria-valuemin="0" aria-valuemax="${goal}" aria-valuenow="${now}" aria-label="${safe(label)}"><span style="--share:${goal ? now / goal : 0}"></span></span>`;

function html(game: GameSnapshot, t: Translate, locale: string) {
  const { streak, today, goal, level, quests } = game;
  const days = streak.days === 1 ? t("game.streakOne") : t("game.streak", { count: streak.days });
  const opened = today.chest > 0;
  return `
<section class="game-today" aria-label="${safe(t("game.today"))}">
  <div class="game-ring" style="--fill:${Math.min(100, (today.xp / goal) * 100)}"${game.goalDone ? " data-lit" : ""}>
    <svg viewBox="0 0 120 120" aria-hidden="true"><circle class="game-chip-track" cx="60" cy="60" r="51" pathLength="100"/><circle class="game-chip-fill" cx="60" cy="60" r="51" pathLength="100"/></svg>
    <p><b class="tabular">${today.xp}</b><span>XP</span></p>
  </div>
  <div>
    <h3>${safe(game.goalDone ? t("game.goalDone") : t("game.goalOf", { now: today.xp, goal }))}</h3>
    <fieldset class="game-goals"><legend>${safe(t("game.goal"))}</legend>${dailyGoals
      .map(
        (value) =>
          `<label><input type="radio" name="game-goal" value="${value}"${value === goal ? " checked" : ""}><span class="tabular">${value}</span></label>`,
      )
      .join("")}</fieldset>
  </div>
</section>
<section>
  <h3>${safe(weekTitle(game, t))}</h3>
  ${weekHtml(game, t, locale)}
  ${streak.days ? `<p class="game-help">${safe(days)}. ${safe(streak.freezes === 1 ? t("game.freezeOne") : t("game.freezes", { count: streak.freezes }))}. ${safe(t("game.freezeHelp"))}</p>` : ""}
</section>
${monthHtml(game.calendar, t)}
<section>
  <h3>${safe(t("game.quests"))}</h3>
  <ul class="game-quests">${quests
    .map((quest) => {
      const text = t(`game.quest.${quest.id}`);
      return `<li${quest.done ? " data-done" : ""}><span>${safe(text)}</span><span class="tabular">${quest.now}/${quest.goal}</span>${bar(quest.now, quest.goal, text)}</li>`;
    })
    .join("")}</ul>
  <p class="game-chest"${opened ? " data-open" : ""}><svg viewBox="0 0 64 56" aria-hidden="true"><path class="chest-lid" d="M8 24V18a10 10 0 0 1 10-10h28a10 10 0 0 1 10 10v6z"/><path class="chest-box" d="M8 28h48v16a6 6 0 0 1-6 6H14a6 6 0 0 1-6-6z"/><path class="chest-lock" d="M27 23h10v11a5 5 0 0 1-10 0z"/></svg><span>${safe(t(opened ? "game.chestOpen" : "game.chestClosed", { count: chestXp }))}</span></p>
</section>
<section>
  <h3>${safe(t("game.level", { level: level.level }))} <span class="tabular">${level.xp} / ${level.size} XP</span></h3>
  ${bar(level.xp, level.size, t("game.level", { level: level.level }))}
</section>`;
}

function medalsHtml(game: GameSnapshot, levels: number, t: Translate) {
  // Modules and paths need the content of the paths; the path pages show those two.
  const medals = medalsOf({ total: game.total, streak: game.streak, levels, modules: 0, paths: 0 })
    .filter(({ id }) => id !== "module-1" && id !== "path-1")
    .sort((a, b) => Number(b.earned) - Number(a.earned) || b.now / b.goal - a.now / a.goal);
  return `<section><h3>${safe(t("game.medals"))}</h3><ul class="game-medals">${medals
    .map(
      (medal) =>
        `<li${medal.earned ? " data-earned" : ""}><svg viewBox="0 0 40 44" aria-hidden="true"><path class="medal-edge" d="M2 20v4a18 18 0 0 0 36 0v-4z"/><circle class="medal-face" cx="20" cy="20" r="18"/><path class="medal-cut" d="${medalGlyph(medal.id)}"/></svg><span>${safe(t(`game.medal.${medal.id}`))}</span><span class="tabular game-help">${medal.earned ? "" : `${medal.now}/${medal.goal}`}</span></li>`,
    )
    .join("")}</ul></section>`;
}

let dialog: HTMLDialogElement | undefined;
export async function openGamePanel() {
  const locale = localeFromPath(location.pathname);
  const [{ t }, game] = await Promise.all([messagesFor(locale), loadGame(), loadStudy()]);
  const draw = (now: GameSnapshot) => {
    const body = dialog?.querySelector(".game-summary");
    if (!body) return;
    const levels = [...studySnapshot().steps].filter((step) => step.startsWith("level:")).length;
    const opened = !!body.querySelector(".game-month[open]");
    body.innerHTML = html(now, t, locale) + medalsHtml(now, levels, t);
    if (opened) body.querySelector(".game-month")?.setAttribute("open", "");
  };
  if (!dialog) {
    dialog = document.createElement("dialog");
    dialog.className = "sheet game-sheet";
    dialog.setAttribute("aria-labelledby", "game-panel-title");
    dialog.innerHTML = `<div class="sheet-grab" data-sheet-grab aria-hidden="true"><svg viewBox="0 0 40 6" focusable="false"><path d="M3 3H37"/></svg></div><div class="sheet-head"><h2 id="game-panel-title" class="sheet-title">${safe(t("game.today"))}</h2><button class="btn btn-text sheet-close" type="button">${safe(t("common.close"))}</button></div><div class="sheet-body game-summary"></div>`;
    document.body.append(dialog);
    bindSheet(dialog);
    document.addEventListener("cogore:player", () => dialog?.close());
    dialog.querySelector(".sheet-close")?.addEventListener("click", () => dialog?.close());
    dialog.addEventListener("click", (event) => {
      if (!(event.target instanceof Element) || !event.target.closest("[data-save-month]")) return;
      const status = dialog?.querySelector('.game-month [role="status"]');
      try {
        saveMonth(gameSnapshot().calendar, t);
        if (status) status.textContent = "";
      } catch {
        if (status) status.textContent = t("game.saveFailed");
      }
    });
    dialog.addEventListener("change", (event) => {
      const value = Number((event.target as HTMLInputElement).value) as DailyGoal;
      if (!dailyGoals.includes(value)) return;
      feedback("pick");
      void setDailyGoal(value).then(() =>
        dialog?.querySelector<HTMLInputElement>(`[name="game-goal"][value="${value}"]`)?.focus(),
      );
    });
    subscribeGame(() => {
      if (dialog?.open) void loadGame().then(draw);
    });
  }
  draw(game);
  openSheet(dialog);
}
