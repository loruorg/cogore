import { nextCard, type ReviewItem, type Session } from "@cogore/study/review";
import type { Translate } from "../../lib/i18n-core";
import type { StudySnapshot } from "../../state/study";

export type HomeStep = [key: string, minutes: number, title: string, href: string];

export function readyCards(session: Session, items: readonly ReviewItem[], now: number) {
  const first = nextCard(session, now);
  if (!first) return null;
  const scheduled = items.some((item) => item.key === first && item.schedule);
  // Learning cards can be in the session but still have a wait before they can be shown.
  const count =
    session.queue.length +
    session.learning.filter(({ key, due }) => key === first || due <= now).length;
  return { count, scheduled };
}

export function nextAction(
  steps: readonly HomeStep[],
  next: HomeStep | undefined,
  study: StudySnapshot,
  cards: ReturnType<typeof readyCards>,
  t: Translate,
) {
  const reopened = steps.find(
    ([key]) => key.startsWith("lesson:") && study.lessons.get(key.slice(7))?.status === "reopened",
  );
  if (cards && (cards.scheduled || !reopened))
    return {
      lead: t("game.recall"),
      href: "/review",
      label:
        cards.count === 1 ? t("game.reviewOne") : t("landing.reviewDue", { count: cards.count }),
    };
  if (reopened)
    return {
      lead: t("game.reopened", { title: reopened[2] }),
      href: reopened[3],
      label: t("game.revisit"),
    };
  if (next)
    return {
      lead: t("game.nextStep", { title: next[2] }),
      href: next[3],
      label: t("paths.resume"),
    };
  return { lead: t("paths.finished"), href: "/paths", label: t("game.choosePath") };
}
