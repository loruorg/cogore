import type { StudyCalendar } from "@cogore/study/game";
import { mark } from "@cogore/ui";
import type { Translate } from "../../lib/i18n-core";
import { safe } from "./week";

function figures({ days, month }: StudyCalendar, t: Translate) {
  return [
    [t("game.monthDays"), days.size],
    [t("game.monthAnswers"), month.total.answers],
    [t("game.monthReviews"), month.total.reviews],
    [t("game.monthLessons"), month.total.lessons],
  ] as const;
}

export function monthHtml(calendar: StudyCalendar, t: Translate) {
  const rows = figures(calendar, t).map(
    ([label, count]) => `<div><dt>${safe(label)}</dt><dd class="tabular">${count}</dd></div>`,
  );
  return `<details class="game-month">
    <summary>${safe(t("game.monthTitle"))}</summary>
    <dl>${rows.join("")}</dl>
    <button class="btn btn-secondary" type="button" data-save-month>${safe(t("game.savePicture"))}</button>
    <p class="game-help" role="status"></p>
  </details>`;
}

/** Draw only the four totals that the learner can see before saving. */
export function saveMonth(calendar: StudyCalendar, t: Translate) {
  const canvas = document.createElement("canvas");
  canvas.width = 1200;
  canvas.height = 1000;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error(t("game.saveFailed"));
  const style = getComputedStyle(document.documentElement);
  const color = (name: string) => style.getPropertyValue(name).trim();
  const ink = color("--silk");
  const muted = color("--silk-muted");
  ctx.fillStyle = color("--mask");
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.save();
  ctx.translate(76, 65);
  ctx.scale(1.6, 1.6);
  for (const [path, paint] of [
    [mark.body, muted],
    [mark.feather, color("--reward")],
    [mark.wing, ink],
    [mark.head, ink],
    [mark.beak, muted],
  ] as const) {
    ctx.fillStyle = paint;
    ctx.fill(new Path2D(path), "evenodd");
  }
  ctx.restore();

  const font = color("--font-ui");
  ctx.fillStyle = ink;
  ctx.font = `700 72px ${font}`;
  ctx.fillText("cogore", 260, 168);
  ctx.font = `650 86px ${font}`;
  ctx.fillText(t("game.monthTitle"), 80, 356, 1040);
  for (const [index, [label, count]] of figures(calendar, t).entries()) {
    const y = 520 + index * 122;
    ctx.fillStyle = muted;
    ctx.textAlign = "left";
    ctx.font = `500 50px ${font}`;
    ctx.fillText(label, 80, y, 725);
    ctx.fillStyle = count ? color("--reward-ink") : ink;
    ctx.textAlign = "right";
    ctx.font = `650 72px ${color("--font-mono")}`;
    ctx.fillText(String(count), 1120, y, 285);
  }
  const link = document.createElement("a");
  link.href = canvas.toDataURL("image/png");
  link.download = `cogore-${calendar.month.start}.png`;
  link.click();
}
