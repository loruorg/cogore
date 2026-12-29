import { judge } from "@cogore/study/estimate";
import type { Translate } from "../../lib/i18n";

export const linkFor = (day: string) => `/estimate?day=${day}`;

export function hint(value: number, answer: number, t: Translate) {
  const grade = judge(value, answer);
  const high = value > answer;
  if (grade === "hit" || grade === "bullseye") {
    const percent = Number((100 * Math.abs(value / answer - 1)).toFixed(1));
    const detail =
      value === answer
        ? t("estimate.exact")
        : t(high ? "estimate.closeHigh" : "estimate.closeLow", { percent: percent || "<0.1" });
    return { good: true, label: t(`estimate.${grade}`), detail };
  }
  return {
    good: false,
    label: t(high ? "estimate.high" : "estimate.low"),
    detail: t(`estimate.${grade}`),
  };
}

export function shareText(
  day: string,
  practice: boolean,
  guesses: readonly number[],
  answer: number,
  t: Translate,
) {
  const title = t(practice ? "estimate.sharePractice" : "estimate.shareTitle", { day });
  const rows = guesses.map((value) => {
    const { good, label, detail } = hint(value, answer, t);
    return good ? label : `${label} (${detail})`;
  });
  return [title, rows.join(" / "), `https://cogore.com${linkFor(day)}`].join("\n");
}
