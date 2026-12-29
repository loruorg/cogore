import { useEffect, useRef } from "react";
import { Icon } from "../../components/Icon";
import type { Translate } from "../../lib/i18n";
import { clockText } from "./Clock";
import { ReviewButton } from "./ReviewButton";
import type { Outcome, Result } from "./Round";

const icons = {
  right: "pass",
  second: "pass",
  close: "minus",
  wrong: "fail",
  shown: "fail",
} as const satisfies Record<Outcome, string>;
const states: Record<Outcome, string> = {
  right: "ok",
  second: "plain",
  close: "warn",
  wrong: "hot",
  shown: "plain",
};

export function Summary({
  results,
  onRetry,
  onNew,
  onChoose,
  t,
}: {
  results: readonly Result[];
  onRetry: (misses: Result[]) => void;
  onNew: () => void;
  onChoose: () => void;
  t: Translate;
}) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    heading.current?.focus({ preventScroll: true });
    heading.current?.parentElement?.scrollIntoView();
  }, []);
  const misses = results.filter((result) => result.outcome !== "right");
  const near = results.filter((result) => ["second", "close"].includes(result.outcome)).length;
  const mean = results.reduce((sum, result) => sum + result.ms, 0) / results.length;
  return (
    <div className="drill-summary">
      <h2 ref={heading} tabIndex={-1}>
        {t("drills.result", { right: results.length - misses.length, total: results.length })}
      </h2>
      <p className="drill-summary-more">
        {near > 0 && `${t("drills.result.close", { count: near })} `}
        {t("drills.result.time", { time: clockText(mean) })}
      </p>
      <ul>
        {results.map((result) => (
          <li key={`${result.question.drill.id}-${result.question.seed}`}>
            <span className="drill-mark" data-state={states[result.outcome]}>
              <Icon name={icons[result.outcome]} />
            </span>
            <span>{result.question.drill.title}</span>
            <span className="drill-muted">{t(`drills.outcome.${result.outcome}`)}</span>
            <span className="tabular drill-muted">{clockText(result.ms)}</span>
          </li>
        ))}
      </ul>
      <div className="drill-actions">
        {misses.length > 0 ? (
          <>
            <button
              className="btn btn-primary btn-lg"
              type="button"
              onClick={() => onRetry(misses)}
            >
              {t("drills.retry")}
            </button>
            <button className="btn btn-text" type="button" onClick={onNew}>
              {t("drills.newRound")}
            </button>
          </>
        ) : (
          <button className="btn btn-primary btn-lg" type="button" onClick={onNew}>
            {t("drills.newRound")}
          </button>
        )}
        <button className="btn btn-text" type="button" onClick={onChoose}>
          {t("drills.otherSet")}
        </button>
        {misses.length > 0 && (
          <ReviewButton
            ids={[...new Set(misses.map((result) => result.question.drill.id))]}
            label="drills.review.addMisses"
            t={t}
          />
        )}
      </div>
    </div>
  );
}
