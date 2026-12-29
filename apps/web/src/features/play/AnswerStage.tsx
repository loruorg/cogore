import type { BuiltLevel, LevelText, PartSpec, PlayerAnswer, TestReport } from "@cogore/schema";
import type { SimOutputSummary } from "@cogore/sim";
import type { ReactNode } from "react";
import { useMessages } from "../../lib/i18n";
import { BriefFigure } from "./BriefFigure";
import { Goals } from "./Goals";
import { PuzzleAnswer } from "./PuzzleAnswer";
import { BriefText } from "./puzzles/BriefText";

import "./puzzles.css";

const kinds = { order: "order", estimate: "estimate", choose: "choose" } as const;

/**
 * The stage of an answer level (Order, Estimate, Choose): the question with its
 * numbers as tokens, the hint card, the goals of a Choose level and the answer controls. Order
 * cards and Choose diagrams are the picture there; an Estimate keeps its concept figure (the
 * chip, the planet) under the answer, with no values on it.
 */
export function AnswerStage({
  level,
  words,
  catalog,
  answer,
  change,
  disabled,
  announce,
  hint,
  showGoals,
  report,
  testing,
  output,
  reveal = true,
}: {
  level: BuiltLevel;
  words: LevelText;
  catalog: readonly PartSpec[];
  answer: PlayerAnswer | null;
  change: (answer: PlayerAnswer) => void;
  disabled: boolean;
  /** Sends a short line to the play status line (the one polite live region). */
  announce: (text: string) => void;
  /** The open hint card, or nothing. */
  hint: ReactNode;
  showGoals: boolean;
  /** The last graded or live report. */
  report: TestReport | null;
  testing: boolean;
  /** The last graded run, after Check. Null before the first check and after a change. */
  output: SimOutputSummary | null;
  /** True while the report is open: an Order level then shows the right order. */
  reveal?: boolean;
}) {
  const { t } = useMessages();
  const type = answer?.type ?? level.spec.type;
  const kind = type in kinds ? kinds[type as keyof typeof kinds] : null;
  return (
    <div className="pz-stage" data-type={type}>
      <div className="answer-intro pz-intro">
        <section className="mission pz-question" aria-label={t("play.mission")}>
          <p className="pz-brief">
            <BriefText text={words.brief} />
          </p>
          {words.pager && <p className="mission-pager">{words.pager}</p>}
        </section>
        {hint}
        {showGoals && (
          <div className="pz-goals">
            <Goals level={level} report={report} testing={testing} />
          </div>
        )}
      </div>
      <PuzzleAnswer
        level={level}
        words={words}
        catalog={catalog}
        answer={answer}
        change={change}
        disabled={disabled}
        announce={announce}
        output={output}
        reveal={reveal}
      />
      {kind === "estimate" && (
        <div className="pz-figure">
          <BriefFigure
            world={level.spec.world}
            span={level.spec.span}
            type={level.spec.type}
            concepts={level.spec.concepts}
            t={t}
          />
        </div>
      )}
    </div>
  );
}
