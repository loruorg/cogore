import { amount } from "@cogore/study/drill";
import { calculate, maxLength, tries } from "@cogore/study/estimate";
import { type FormEvent, type Ref, useEffect, useImperativeHandle, useRef, useState } from "react";
import { feedback } from "../../lib/feedback";
import type { Translate } from "../../lib/i18n";

const keys = [
  ["7"],
  ["8"],
  ["9"],
  ["÷", "divide"],
  ["⌫", "delete"],
  ["4"],
  ["5"],
  ["6"],
  ["×", "times"],
  ["C", "clear"],
  ["1"],
  ["2"],
  ["3"],
  ["−", "minus"],
  ["(", "open"],
  [".", "decimal"],
  ["0"],
  ["e", "power"],
  ["+", "plus"],
  [")", "close"],
] as const;

export type Pad = { insert: (value: number) => void };

export function Calculator({
  ref,
  unit,
  count,
  busy,
  onGuess,
  t,
}: {
  ref: Ref<Pad>;
  unit: string;
  count: number;
  busy: boolean;
  onGuess: (guess: number) => void;
  t: Translate;
}) {
  const input = useRef<HTMLInputElement>(null);
  const [text, setText] = useState("");
  const [error, setError] = useState(false);
  const value = calculate(text, unit);

  useEffect(() => {
    if (window.matchMedia("(pointer: fine)").matches) input.current?.focus({ preventScroll: true });
  }, []);

  const edit = (next: string) => {
    setText(next);
    setError(false);
  };

  const press = (key: string, factor = false) => {
    const field = input.current;
    if (!field || busy) return;
    feedback("pick");
    const start = field.selectionStart ?? text.length;
    const end = field.selectionEnd ?? start;
    const remove = key === "⌫";
    const from = remove && start === end ? Math.max(0, start - 1) : start;
    const multiply = factor && /[\d)]$/u.test(text.slice(0, start));
    const inserted = remove ? "" : multiply ? `×${key}` : key;
    const next = key === "C" ? "" : text.slice(0, from) + inserted + text.slice(end);
    if (next.length > maxLength) return;
    const caret = key === "C" ? 0 : from + inserted.length;
    edit(next);
    field.focus({ preventScroll: true });
    // On a long question bring the bottom key into reach without covering the inputs.
    if (field.form && field.form.getBoundingClientRect().bottom > window.innerHeight)
      field.form.scrollIntoView({ block: "nearest" });
    requestAnimationFrame(() => field.setSelectionRange(caret, caret));
  };

  useImperativeHandle(ref, () => ({
    insert: (n) => press(String(Number(n.toPrecision(10))), true),
  }));

  const check = (event: FormEvent) => {
    event.preventDefault();
    if (busy) return;
    if (value === undefined) {
      setError(true);
      input.current?.focus({ preventScroll: true });
      return;
    }
    onGuess(value);
  };

  return (
    <form className="est-form" onSubmit={check} aria-labelledby="est-question">
      <div className="est-count">
        <label htmlFor="est-field">{t("estimate.field", { unit })}</label>
        <span>{t("estimate.tries", { number: count + 1 })}</span>
      </div>
      <div className="est-track" aria-hidden="true">
        {Array.from({ length: tries }, (_, i) => i + 1).map((n) => (
          <span key={n} data-state={n <= count ? "done" : n === count + 1 ? "now" : "next"} />
        ))}
      </div>
      <div className="est-display">
        <input
          id="est-field"
          ref={input}
          value={text}
          onChange={(e) => edit(e.currentTarget.value)}
          type="text"
          inputMode="none"
          enterKeyHint="done"
          autoComplete="off"
          autoCorrect="off"
          autoCapitalize="off"
          maxLength={maxLength}
          spellCheck={false}
          readOnly={busy}
          aria-invalid={error || undefined}
          aria-describedby="est-read"
          placeholder={t("estimate.formula")}
        />
        <span aria-hidden="true">{unit}</span>
      </div>
      <p id="est-read" role="status" data-error={error || undefined}>
        {error
          ? t("estimate.error")
          : value === undefined
            ? t("estimate.hint")
            : t("drills.answer.read", { value: amount(value, unit, 6) })}
      </p>
      <fieldset className="est-keys" aria-label={t("estimate.keypad")}>
        {keys.map(([key, name]) => (
          <button
            type="button"
            key={key}
            data-op={name ? true : undefined}
            aria-label={name ? t(`estimate.${name}`) : undefined}
            aria-disabled={busy}
            onClick={() => press(key)}
          >
            {name === "delete" ? (
              <svg
                aria-hidden="true"
                viewBox="0 0 24 24"
                width="24"
                height="24"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.8"
                strokeLinejoin="round"
                strokeLinecap="round"
              >
                <path d="M8 5H22V19H8L2 12ZM12 9L18 15M12 15L18 9" />
              </svg>
            ) : (
              key
            )}
          </button>
        ))}
      </fieldset>
      <button type="submit" className="btn btn-primary btn-lg" disabled={busy}>
        {t("estimate.check")}
      </button>
    </form>
  );
}
