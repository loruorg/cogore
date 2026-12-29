import type { Translate } from "../../lib/i18n-core";

/** `45 min`, `2 h 30 min`, and from 10 hours only `31 h`. */
export function duration(minutes: number, t: Translate): string {
  if (minutes >= 600) return t("study.hours", { hours: Math.round(minutes / 60) });
  const hours = Math.floor(minutes / 60);
  const rest = Math.round(minutes % 60);
  if (!hours) return t("study.minutes", { minutes: rest });
  return rest ? t("study.hoursMinutes", { hours, minutes: rest }) : t("study.hours", { hours });
}
