/**
 * The board game section of the home page for returning players (HOME-01). Everything here is local: the Daily number comes
 * from the UTC date and progress from IndexedDB, so a visit sends no API request (LAND-08).
 * With JavaScript off the server HTML offers level 1.
 */
import { dailyDay, dailyNumber } from "../../lib/daily-number";
import { fill } from "../../lib/fill";
import { localDB } from "../../state/local";
import { dueReview, type ReviewLevel } from "../../state/review";
import { localPassDays, streakFromDays } from "../../state/streak";

export interface CoreLevel extends ReviewLevel {
  title: string;
}
/** What the board game section shows to a returning player. */
export interface HomeState {
  href: string;
  label: string;
  where: string;
  line: { href: string; text: string }[];
}

/** Shows the next level, or level 1 for `null`. */
export function applyHome(actions: HTMLElement, state: HomeState | null) {
  const play = actions.querySelector<HTMLAnchorElement>("[data-home-play]");
  const label = actions.querySelector<HTMLElement>("[data-home-play-label]");
  if (!play || !label) return;
  for (const old of document.querySelectorAll("[data-home-where], [data-home-line]")) old.remove();
  if (!state) {
    play.href = play.dataset.first ?? play.href;
    label.textContent = play.dataset.firstLabel ?? label.textContent;
    return;
  }
  play.href = state.href;
  label.textContent = state.label;
  const where = document.createElement("p");
  where.className = "landing-next";
  where.dataset.homeWhere = "";
  where.textContent = state.where;
  actions.before(where);
  if (state.line.length) {
    const line = document.createElement("p");
    line.className = "landing-return";
    line.dataset.homeLine = "";
    state.line.forEach((part, index) => {
      if (index) line.append(" · ");
      const link = document.createElement("a");
      link.href = part.href;
      link.textContent = part.text;
      line.append(link);
    });
    actions.after(line);
  }
}

/** The returning-player state from local progress, or null for a first visit. */
export function homeState(
  core: readonly CoreLevel[],
  passedAt: (id: string) => number | null,
  words: Record<string, string | undefined>,
  now: number,
  streak = 0,
  locale = "en",
): HomeState | null {
  if (!core.some((level) => passedAt(level.id) !== null)) return null;
  const index = core.findIndex((level) => passedAt(level.id) === null);
  const next = index >= 0 ? core[index] : undefined;
  const line: HomeState["line"] = [];
  const review = dueReview(core, passedAt, next?.id ?? null, now);
  if (review && words.review)
    line.push({
      href: `/play/${review.levelId}`,
      text: fill(words.review, { concept: review.concept }),
    });
  const number = dailyNumber(now);
  if (number && words.daily)
    line.push({
      href: "/daily",
      text: fill(words.daily, {
        date: dailyDay(number, locale, { month: "long", day: "numeric" }),
      }),
    });
  if (streak > 0 && words.streak)
    line.push({ href: "/daily", text: fill(words.streak, { count: streak }) });
  return next
    ? {
        href: `/play/${next.id}`,
        label: fill(words.continue ?? "", { title: next.title }),
        where: fill(words.where ?? "", { position: index + 1, total: core.length }),
        line,
      }
    : { href: "/map", label: words.openMap ?? "", where: words.done ?? "", line };
}

function readCore(): CoreLevel[] {
  try {
    const value: unknown = JSON.parse(document.getElementById("home-core")?.textContent ?? "[]");
    return Array.isArray(value) ? (value as CoreLevel[]) : [];
  } catch {
    return [];
  }
}

export async function startHome(actions: HTMLElement) {
  const core = readCore();
  let entries: { levelRef: string; firstPassAt?: string | null | undefined }[];
  try {
    entries = await (await localDB()).getAll("progress");
  } catch {
    return;
  }
  const passes = new Map<string, number>();
  for (const entry of entries) {
    const at = entry.firstPassAt ? Date.parse(entry.firstPassAt) : Number.NaN;
    if (Number.isFinite(at)) passes.set(entry.levelRef, at);
  }
  const now = Date.now();
  const today = dailyNumber(now);
  const streak = today ? streakFromDays(localPassDays(entries), today).current : 0;
  const state = homeState(
    core,
    (id) => passes.get(id) ?? null,
    { ...actions.dataset },
    now,
    streak,
    document.documentElement.lang || "en",
  );
  applyHome(actions, state);
}
