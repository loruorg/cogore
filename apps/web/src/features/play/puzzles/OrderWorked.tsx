import type { BuiltLevel, LevelText } from "@cogore/schema";
import type { CSSProperties } from "react";
import type { Translate } from "../../../lib/i18n";
import { Glyph } from "./Glyph";
import { stepGlyph } from "./glyphs";
import { LogAxis } from "./LogAxis";
import { domainFor, formatTime, logPosition } from "./scale";
import { WorkedTerms } from "./WorkedTerms";
import { orderTerms, stepNotes, stepSeconds } from "./worked";

type OrderPuzzle = NonNullable<BuiltLevel["spec"]["orderPuzzle"]>;

/**
 * The worked answer of an Order level in the report: the right order with one bar
 * per step on a log time scale (so each power of ten shows), or one worked line per step, or
 * the sum or ratio that explains the order.
 */
export function OrderWorked({
  puzzle,
  words,
  order,
  t,
}: {
  puzzle: OrderPuzzle;
  words: LevelText;
  /** The order to show: the player's order on a pass, else the closest right order. */
  order: readonly string[];
  t: Translate;
}) {
  const times = stepSeconds(puzzle);
  const notes = stepNotes(puzzle, words);
  const terms = orderTerms(puzzle);
  const label = (step: string) => words.steps?.[step] ?? step;
  const domain = times ? domainFor([...times.values()]) : null;
  return (
    <>
      {times && domain ? (
        <div className="pz-bars">
          <div className="pz-bars-axis" aria-hidden="true">
            <LogAxis domain={domain} unit="s" />
          </div>
          <ol className="pz-bars-list">
            {order.map((step, index) => {
              const seconds = times.get(step) ?? 0;
              return (
                <li
                  key={step}
                  className="pz-bars-row"
                  style={{ "--i": index, "--at": logPosition(seconds, domain) } as CSSProperties}
                >
                  <span className="pz-bars-label">
                    <Glyph name={stepGlyph(step, label(step))} />
                    <span>{label(step)}</span>
                  </span>
                  <span className="pz-bars-track" aria-hidden="true">
                    <span className="pz-bar-fill" />
                  </span>
                  <span className="pz-bars-value tabular">{formatTime(seconds)}</span>
                </li>
              );
            })}
          </ol>
        </div>
      ) : (
        <ol className="pz-sequence">
          {order.map((step, index) => (
            <li key={step} style={{ "--i": index } as CSSProperties}>
              <span className="pz-sequence-index tabular" aria-hidden="true">
                {index + 1}
              </span>
              <span className="pz-sequence-body">
                <span className="pz-sequence-label">
                  <Glyph name={stepGlyph(step, label(step))} />
                  {label(step)}
                </span>
                {notes.get(step) && <span className="pz-sequence-note">{notes.get(step)}</span>}
              </span>
            </li>
          ))}
        </ol>
      )}
      <WorkedTerms steps={terms} words={words} t={t} />
    </>
  );
}
