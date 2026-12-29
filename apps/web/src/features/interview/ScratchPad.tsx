import { evaluate } from "@cogore/study";
import { num } from "@cogore/study/drill";
import { useId } from "react";
import { Icon } from "../../components/Icon";
import type { Translate } from "../../lib/i18n";
import type { Estimate } from "./draft";

const example = "6 * 70e9 * 15e12";

export function sumValue(sum: string): number | undefined {
  try {
    const value = evaluate(sum.replaceAll("×", "*"));
    return Number.isFinite(value) ? value : undefined;
  } catch {
    return undefined;
  }
}

/** Notes, and estimates that compute themselves. */
export function ScratchPad({
  notes,
  estimates,
  onNotes,
  onEstimates,
  t,
}: {
  notes: string;
  estimates: readonly Estimate[];
  onNotes: (notes: string) => void;
  onEstimates: (estimates: Estimate[]) => void;
  t: Translate;
}) {
  const id = useId();
  const change = (row: number, part: Partial<Estimate>) =>
    onEstimates(estimates.map((item) => (item.id === row ? { ...item, ...part } : item)));
  return (
    <div className="case-pad">
      <h2>
        <label htmlFor={`${id}-notes`}>{t("interview.round.notes")}</label>
      </h2>
      <textarea
        id={`${id}-notes`}
        rows={9}
        value={notes}
        placeholder={t("interview.round.notesHint")}
        onChange={(event) => onNotes(event.target.value)}
      />
      <h2>{t("interview.round.estimates")}</h2>
      <ul>
        {estimates.map((item) => {
          const value = sumValue(item.sum);
          return (
            <li key={item.id}>
              <input
                type="text"
                autoComplete="off"
                aria-label={t("interview.round.estimateLabel")}
                placeholder={t("interview.round.estimateLabel")}
                value={item.label}
                onChange={(event) => change(item.id, { label: event.target.value })}
              />
              <button
                className="btn btn-text"
                type="button"
                aria-label={t("interview.round.estimateRemove")}
                onClick={() => onEstimates(estimates.filter((other) => other.id !== item.id))}
              >
                <Icon name="close" />
              </button>
              <input
                type="text"
                autoComplete="off"
                autoCapitalize="off"
                spellCheck={false}
                aria-label={t("interview.round.estimateSum")}
                placeholder={example}
                value={item.sum}
                onChange={(event) => change(item.id, { sum: event.target.value })}
              />
              <output className="tabular">
                {value !== undefined
                  ? `= ${num(value, 5)}`
                  : item.sum.trim() && t("interview.round.estimateBad")}
              </output>
            </li>
          );
        })}
      </ul>
      <button
        className="btn btn-secondary"
        type="button"
        onClick={() =>
          onEstimates([
            ...estimates,
            { id: Math.max(0, ...estimates.map((item) => item.id)) + 1, label: "", sum: "" },
          ])
        }
      >
        <Icon name="plus" />
        {t("interview.round.estimateAdd")}
      </button>
    </div>
  );
}
