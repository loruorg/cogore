import type { MessageKey } from "@cogore/i18n";
import type { LevelText, WorkedStep } from "@cogore/schema";
import { type CSSProperties, Fragment } from "react";
import type { Translate } from "../../../lib/i18n";
import { formatNumber, unitText } from "./scale";
import { operationSigns, sumShares } from "./worked";

const operationWords: Record<string, MessageKey> = {
  ceiling: "report.operation.ceiling",
  logarithm: "report.operation.logarithm",
  binomial: "report.operation.binomial",
};

/**
 * The worked steps of an Estimate (or of an Order level that sums or compares): one row per
 * step with its line, its inputs as chips and its result. A sum also draws its parts as one
 * bar, so the largest term shows at once. The last result is the answer.
 */
export function WorkedTerms({
  steps,
  words,
  t,
}: {
  steps: readonly WorkedStep[];
  words: LevelText;
  t: Translate;
}) {
  if (steps.length === 0) return null;
  const sign = (operation: string) =>
    operationWords[operation] ? t(operationWords[operation]) : (operationSigns[operation] ?? "");
  return (
    <ol className="pz-terms">
      {steps.map((step, index) => {
        const shares = sumShares(step);
        const line = words.worked[step.textKey];
        const unit = unitText(step.unit);
        const plain = step.operation === "identity" || step.operands.length < 2;
        return (
          <li
            key={step.textKey}
            className="pz-term"
            data-last={index === steps.length - 1 || undefined}
            style={{ "--i": index } as CSSProperties}
          >
            <span className="pz-term-index tabular" aria-hidden="true">
              {index + 1}
            </span>
            <div className="pz-term-body">
              {line && <p className="pz-term-line">{line}</p>}
              <p className="pz-equation tabular">
                {!plain &&
                  step.operands.map((value, at) => (
                    // biome-ignore lint/suspicious/noArrayIndexKey: Operands repeat (30 + 30 + 30) and keep their order.
                    <Fragment key={at}>
                      {at > 0 && <span className="pz-sign">{sign(step.operation)}</span>}
                      <span className="pz-chip">{formatNumber(value, 5)}</span>
                    </Fragment>
                  ))}
                {!plain && <span className="pz-sign">=</span>}
                <span className="pz-chip pz-result">
                  {formatNumber(step.result, 5)}
                  {unit && unit !== "ratio" ? ` ${unit}` : ""}
                </span>
              </p>
              {shares && (
                <span className="pz-stack" aria-hidden="true">
                  {shares.map((share, at) => (
                    <span
                      // biome-ignore lint/suspicious/noArrayIndexKey: The parts of one sum keep their order.
                      key={at}
                      className="pz-stack-part"
                      style={{ "--share": share, "--j": at } as CSSProperties}
                    >
                      <span className="pz-stack-label tabular">
                        {formatNumber(step.operands[at] ?? 0)}
                      </span>
                    </span>
                  ))}
                </span>
              )}
            </div>
          </li>
        );
      })}
    </ol>
  );
}
