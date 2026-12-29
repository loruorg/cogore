import type { PropertySpec } from "@cogore/schema";
import { useEffect, useId, useState } from "react";
import { useMessages } from "../../lib/i18n";
import { propName, propUnit, propValue } from "../../lib/part-text";

export interface PropertyLabels {
  label: string;
  help?: string;
  optionLabels?: Readonly<Record<string, string>>;
}

/** Big numbers move by their second digit: 1000 steps by 100, 7 steps by 1. */
function stepFor(value: number) {
  return Math.max(1, 10 ** (Math.floor(Math.log10(Math.max(1, Math.abs(value)))) - 1));
}

export function PropertyField({
  name,
  spec,
  value,
  disabled,
  commit,
  labels,
}: {
  name: string;
  spec: PropertySpec;
  value: unknown;
  disabled: boolean;
  commit: (value: unknown) => void;
  labels?: PropertyLabels;
}) {
  const { t } = useMessages();
  const helpId = useId();
  const encode = (value: unknown) =>
    Array.isArray(value) ? value.join(", ") : String(value ?? spec.default);
  const [draft, setDraft] = useState(encode(value));
  useEffect(
    () => setDraft(Array.isArray(value) ? value.join(", ") : String(value ?? spec.default)),
    [value, spec.default],
  );
  const label = labels?.label ?? propName(t, name);
  const accessibleLabel = label;
  const unit = spec.type === "number" ? propUnit(t, name, spec.unit) : null;
  if (spec.type === "boolean")
    return (
      <label className="boolean-field">
        <input
          type="checkbox"
          aria-label={accessibleLabel}
          disabled={disabled}
          checked={Boolean(value ?? spec.default)}
          onChange={(event) => commit(event.target.checked)}
        />
        {label}
      </label>
    );
  if (spec.type === "string" && spec.values.length)
    return (
      <label>
        {label}
        <select
          aria-label={accessibleLabel}
          disabled={disabled}
          value={String(value ?? spec.default)}
          onChange={(event) => commit(event.target.value)}
        >
          {spec.values.map((option) => (
            <option key={option} value={option}>
              {labels?.optionLabels?.[option] ?? propValue(t, option)}
            </option>
          ))}
        </select>
      </label>
    );
  const stepper =
    spec.type === "number" &&
    spec.integer &&
    Number.isFinite(spec.min) &&
    Number.isFinite(spec.max);
  if (stepper) {
    const current = Number(value ?? spec.default);
    const set = (next: number) => {
      const clamped = Math.min(spec.max, Math.max(spec.min, next));
      if (clamped !== current) commit(clamped);
    };
    return (
      <div className="field-stepper">
        <span className="field-label" aria-hidden="true">
          {label}
          {unit ? ` (${unit})` : ""}
        </span>
        <div className="field-stepper-controls">
          <button
            type="button"
            aria-label={`${label} −`}
            disabled={disabled || current <= spec.min}
            onClick={() => set(current - stepFor(current - 1))}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M6 12H18" />
            </svg>
          </button>
          <input
            aria-label={label}
            aria-describedby={labels?.help ? helpId : undefined}
            type="number"
            inputMode="numeric"
            disabled={disabled}
            min={spec.min}
            max={spec.max}
            step={1}
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            onBlur={() => {
              // A typed value goes to the model as it is, so the model rejects a value
              // that is not a whole number or is out of range, and the field shows the
              // saved value again. Only the − and + buttons stay inside the limits.
              const next = Number(draft);
              if (draft.trim() && Number.isFinite(next) && next !== current) commit(next);
              setDraft(encode(value));
            }}
          />
          <button
            type="button"
            aria-label={`${label} +`}
            disabled={disabled || current >= spec.max}
            onClick={() => set(current + stepFor(current))}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M6 12H18M12 6V18" />
            </svg>
          </button>
        </div>
        {labels?.help && <small id={helpId}>{labels.help}</small>}
      </div>
    );
  }
  return (
    <label>
      {label}
      {unit ? ` (${unit})` : ""}
      <input
        aria-label={accessibleLabel}
        aria-describedby={labels?.help ? helpId : undefined}
        type={spec.type === "number" ? "number" : "text"}
        // Phone number pads have no minus key, so a field that takes negatives keeps the full one.
        inputMode={
          spec.type === "number" && (spec.min ?? -1) >= 0
            ? spec.integer
              ? "numeric"
              : "decimal"
            : undefined
        }
        autoCapitalize="none"
        autoCorrect="off"
        spellCheck={false}
        enterKeyHint="done"
        disabled={disabled}
        value={draft}
        {...(spec.type === "number"
          ? { min: spec.min, max: spec.max, step: spec.integer ? 1 : "any" }
          : {})}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={() => {
          const next =
            spec.type === "number"
              ? draft.trim()
                ? Number(draft)
                : Number.NaN
              : spec.type === "list"
                ? draft
                    .split(",")
                    .map((item) => item.trim())
                    .filter(Boolean)
                : draft;
          if (encode(value) !== draft) commit(next);
          setDraft(encode(value));
        }}
      />
      {labels?.help && <small id={helpId}>{labels.help}</small>}
    </label>
  );
}
