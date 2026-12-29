import { shiftDay, weeklyGoal, weekOf } from "@cogore/study/game";
import type { Translate } from "../../lib/i18n-core";
import type { GameSnapshot } from "../../state/game";

export const safe = (text: string) =>
  text.replace(/[&<>"]/g, (letter) => `&#${letter.charCodeAt(0)};`);

export function weekTitle({ calendar }: GameSnapshot, t: Translate) {
  const count = calendar.week.days;
  if (count === 0) return t("game.weekTitle");
  return count === 1 ? t("game.weekOne") : t("game.weekDays", { count });
}

export function weekHtml(game: GameSnapshot, t: Translate, locale: string) {
  const monday = weekOf(game.day);
  const name = new Intl.DateTimeFormat(locale, { weekday: "narrow", timeZone: "UTC" });
  const long = new Intl.DateTimeFormat(locale, { weekday: "long", timeZone: "UTC" });
  const frozen = new Set(game.streak.frozen);
  const { days, week } = game.calendar;
  const dates = Array.from({ length: 7 }, (_, index) => {
    const day = shiftDay(monday, index);
    const date = new Date(`${day}T00:00:00Z`);
    const state = days.has(day)
      ? "lit"
      : frozen.has(day)
        ? "frozen"
        : day > game.day
          ? "later"
          : "open";
    const description = [long.format(date)];
    if (state === "lit")
      description.push(t("game.studied"), t("game.xp", { count: game.days.get(day) ?? 0 }));
    else if (state === "frozen") description.push(t("game.frozen"));
    return `<li data-state="${state}"${day === game.day ? ' aria-current="date"' : ""}><span class="game-day" aria-hidden="true"></span><span aria-hidden="true">${safe(name.format(date))}</span><span class="sr-only">${safe(description.join(", "))}</span></li>`;
  }).join("");
  const goal = week.reached ? t("game.weekDone") : t("game.weekGoal", { count: weeklyGoal });
  const last =
    week.last === 1
      ? t("game.lastWeekOne")
      : week.last
        ? t("game.lastWeek", { count: week.last })
        : "";
  return `<ol class="game-week">${dates}</ol>
  ${week.possible ? `<p class="game-help"${week.reached ? " data-week-done" : ""}>${safe(goal)}</p>` : ""}
  ${last ? `<p class="game-help">${safe(last)}</p>` : ""}`;
}
