import type { Translate } from "../../lib/i18n";
import type { StreakView } from "../../state/streak";

/** The star of the level map, so a star reads the same on every page. */
const star = "M8 1.5L9.9 5.6L14.2 6.1L11 9.1L11.9 13.4L8 11.2L4.1 13.4L5 9.1L1.8 6.1L6.1 5.6Z";

/** Three stars; the earned ones are filled. One image for screen readers. */
export function StarPads({ count, t }: { count: number; t: Translate }) {
  return (
    <span className="daily-stars" role="img" aria-label={t("progress.starsOf", { count })}>
      {[1, 2, 3].map((index) => (
        <svg
          key={index}
          viewBox="0 0 16 16"
          data-on={index <= count}
          style={{ "--i": index } as React.CSSProperties}
          aria-hidden="true"
        >
          <path d={star} />
        </svg>
      ))}
    </span>
  );
}

/**
 * RET-02 and RET-12: one plain line, "Streak 12 · 1 freeze". After a covered gap a second
 * line says a freeze kept the streak; after a break it names the old and the best streak.
 * No flame, no color change, no loss language. A guest streak says "This device".
 */
export function StreakLine({
  streak,
  device,
  t,
}: {
  streak: StreakView | null;
  device: boolean;
  t: Translate;
}) {
  if (!streak || (!streak.current && !streak.best)) return null;
  if (!streak.current)
    return (
      <div className="daily-fact daily-fact-streak">
        <p className="daily-streak" data-streak="ended">
          {streak.ended
            ? t("progress.streakEnded", { count: streak.ended, best: streak.best })
            : t("progress.streakBest", { best: streak.best })}
          {device ? ` · ${t("progress.thisDevice")}` : ""}
        </p>
      </div>
    );
  const parts = [t("progress.streak", { count: streak.current })];
  if (streak.freezes === 1) parts.push(t("progress.freeze"));
  else if (streak.freezes > 1) parts.push(t("progress.freezes", { count: streak.freezes }));
  if (device) parts.push(t("progress.thisDevice"));
  return (
    <div className="daily-fact daily-fact-streak">
      <p className="daily-streak" data-streak="current">
        {parts.join(" · ")}
      </p>
      {streak.kept && (
        <p className="daily-streak-note" data-streak="kept">
          {t("progress.freezeKept")}
        </p>
      )}
    </div>
  );
}
