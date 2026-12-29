import type { BuiltLevel, LevelText, PartSpec, PlayerAnswer } from "@cogore/schema";
import type { SimOutputSummary } from "@cogore/sim";
import { useMemo } from "react";
import { useMessages } from "../../lib/i18n";
import { ChooseCards } from "./puzzles/ChooseCards";
import { EstimateDial } from "./puzzles/EstimateDial";
import { stepGlyph } from "./puzzles/glyphs";
import { OrderBoard, type OrderView } from "./puzzles/OrderBoard";
import { domainFor, rulerDomain } from "./puzzles/scale";
import { WorkedTerms } from "./puzzles/WorkedTerms";
import { orderResult, orderTerms, playerMarks, stepNotes, stepSeconds } from "./puzzles/worked";

export function initialAnswer(level: BuiltLevel): PlayerAnswer | null {
  if (level.spec.estimate) return { type: "estimate", value: 1, unit: level.spec.estimate.unit };
  if (level.spec.orderPuzzle) return { type: "order", steps: [...level.spec.orderPuzzle.steps] };
  if (level.spec.choose) return { type: "choose", option: "" };
  return null;
}

/**
 * The answer controls of an Order, Estimate or Choose level. `output` is the last
 * checked run: with it, each control shows the result in place.
 */
export function PuzzleAnswer({
  level,
  words,
  catalog = [],
  answer,
  change,
  disabled,
  announce,
  output = null,
  reveal = true,
}: {
  level: BuiltLevel;
  words: LevelText;
  catalog?: readonly PartSpec[];
  answer: PlayerAnswer | null;
  change: (answer: PlayerAnswer) => void;
  disabled: boolean;
  /** Sends a short line to the play status line (the one polite live region). */
  announce?: (text: string) => void;
  output?: SimOutputSummary | null;
  /**
   * Show the right order after a failed check. The stage shows it while the report is open;
   * after that the player's own order comes back with a mark on each card.
   */
  reveal?: boolean;
}) {
  const { t } = useMessages();
  const pass = output ? output.report.pass : null;
  const puzzle = level.spec.orderPuzzle;
  const steps = answer?.type === "order" ? answer.steps : null;
  const view = useMemo((): (OrderView & { shown: string[] }) | null => {
    if (pass === null || !steps || !puzzle) return null;
    if (!pass && !reveal)
      return {
        shown: [...steps],
        marks: playerMarks(puzzle, steps),
        times: null,
        domain: null,
        notes: new Map(),
      };
    const { shown, marks } = orderResult(puzzle, steps, pass);
    const times = stepSeconds(puzzle);
    return {
      shown,
      marks,
      times,
      domain: times ? domainFor([...times.values()]) : null,
      // A time per step says it all; its worked line would repeat the number.
      notes: times ? new Map() : stepNotes(puzzle, words),
    };
  }, [pass, steps, puzzle, words, reveal]);
  const estimate = level.spec.estimate;
  const domain = useMemo(
    () => (estimate ? rulerDomain(estimate.answer, level.spec.id, estimate.unit) : null),
    [estimate, level.spec.id],
  );
  if (!answer) return null;
  if (answer.type === "estimate" && estimate && domain)
    return (
      <EstimateDial
        value={answer.value}
        unit={answer.unit}
        answer={estimate.answer}
        bands={estimate.bands}
        domain={domain}
        worked={estimate.worked}
        words={words}
        change={(value) => change({ ...answer, value })}
        disabled={disabled}
        pass={pass}
        t={t}
      />
    );
  if (answer.type === "choose")
    return (
      <ChooseCards
        level={level}
        words={words}
        catalog={catalog}
        option={answer.option}
        change={(option) => change({ type: "choose", option })}
        disabled={disabled}
        checked={pass === null ? null : answer.option}
        t={t}
      />
    );
  if (answer.type !== "order" || !puzzle) return null;
  const label = (step: string) => words.steps?.[step] ?? step;
  const shown = view?.shown ?? answer.steps;
  const terms = pass === null ? [] : orderTerms(puzzle);
  return (
    <>
      <OrderBoard
        shown={shown}
        view={view}
        label={label}
        glyph={(step) => stepGlyph(step, label(step))}
        disabled={disabled}
        commit={(next) => change({ type: "order", steps: next })}
        announce={announce ?? (() => {})}
        t={t}
      />
      {terms.length > 0 && (
        <div className="puzzle-answer pz-worked pz-order-terms">
          <WorkedTerms steps={terms} words={words} t={t} />
        </div>
      )}
    </>
  );
}
