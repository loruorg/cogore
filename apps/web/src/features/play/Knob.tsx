import type { MessageKey } from "@cogore/i18n";
import type { PartSpec, PropertySpec } from "@cogore/schema";
import { type CSSProperties, useEffect, useId, useRef, useState } from "react";
import { type Translate, translator, useMessages } from "../../lib/i18n";
import { propName, propUnit, propValue } from "../../lib/part-text";

/** Units the catalog does not name. */
const units: Record<string, string> = {
  rateLimit: "req/s",
  vcpu: "vCPU",
  rpm: "req/min",
};

/** Knobs with a one-line meaning. */
const meanings = new Set([
  "rateLimit",
  "burst",
  "vcpu",
  "ramGb",
  "replicas",
  "sizeGb",
  "ttlS",
  "timeoutMs",
  "healthIntervalS",
  "healthThreshold",
  "groupCommitMs",
  "feeBid",
  "batchSize",
  "threshold",
  "similarityThreshold",
  "prefixCacheRatio",
  "payloadFactor",
  "compressionLevel",
  "efSearch",
  "leaseS",
  "readQuorum",
  "writeQuorum",
  "staleWhileRevalidateS",
  "autoscale",
  "minReplicas",
  "maxReplicas",
  "targetUtilization",
  "workerPool",
  "cpuMs",
  "partitions",
  "consumers",
  "prefetch",
  "visibilityTimeoutS",
  "coalescing",
  "originShield",
  "index",
  "indexCount",
]);

/** The one-line meaning of a knob, or null. */
export function knobMeaning(name: string, t: Translate): string | null {
  return meanings.has(name) ? t(`play.knob.${name}` as MessageKey) : null;
}

const significant = (value: number, digits = 2) => {
  if (value === 0 || !Number.isFinite(value)) return value;
  const scale = 10 ** (Math.floor(Math.log10(Math.abs(value))) - digits + 1);
  return Math.round(value / scale) * scale;
};
const clean = (value: number) => Number(value.toPrecision(6));

const english = translator();

/** A knob value with its unit: "6,000 req/s", "0.5 vCPU", "30 s". */
export function knobText(
  name: string,
  spec: PropertySpec,
  value: unknown,
  t: Translate = english,
): string {
  if (spec.type === "number") {
    const unit = units[name] ?? propUnit(t, name, spec.unit);
    const number = Number(value ?? spec.default).toLocaleString("en", {
      maximumFractionDigits: 3,
    });
    return unit ? `${number} ${unit}` : number;
  }
  if (spec.type === "string") return propValue(t, String(value ?? spec.default));
  return String(value ?? spec.default);
}

type NumberSpec = Extract<PropertySpec, { type: "number" }>;

/** The slider range: around the level value, on a log scale when the range is wide. */
export function knobRange(spec: NumberSpec, start: number) {
  const base = start > 0 ? start : spec.default > 0 ? spec.default : 1;
  const wide = spec.max / Math.max(spec.min, base / 16) > 200;
  if (!wide) return { lo: spec.min, hi: spec.max, log: false };
  return {
    lo: Math.max(spec.min, base / 16),
    hi: Math.min(spec.max, base * 16),
    log: true,
  };
}

/** The next value of a − or + press: one unit for small whole numbers, else about 25 percent. */
export function knobStep(spec: NumberSpec, value: number, direction: 1 | -1): number {
  let next: number;
  if (spec.integer && Math.abs(value) < 20) next = value + direction;
  else if (value === 0) next = direction > 0 ? Math.max(spec.min, 1) : spec.min;
  else next = significant(direction > 0 ? value * 1.25 : value / 1.25);
  if (spec.integer) next = Math.round(next);
  if (next === value) next = value + direction * (spec.integer ? 1 : Math.abs(value) * 0.1);
  return clean(Math.min(spec.max, Math.max(spec.min, next)));
}

/**
 * One tunable setting: its name, the value with its unit, one line of
 * meaning, and a control. Numbers get a slider and − and + buttons; a mark on the track
 * shows the level's start value. A yes or no setting is a switch.
 */
export function Knob({
  name,
  spec,
  value,
  start,
  disabled,
  commit,
}: {
  name: string;
  spec: PropertySpec;
  value: unknown;
  /** The value at the start of the level. */
  start: unknown;
  disabled: boolean;
  commit: (value: unknown) => void;
}) {
  const { t } = useMessages();
  const id = useId();
  const meaning = knobMeaning(name, t);
  const label = propName(t, name);
  if (spec.type === "boolean") {
    const on = Boolean(value ?? spec.default);
    return (
      <div className="knob" data-kind="switch">
        <div className="knob-head">
          <span className="knob-name" id={`${id}-name`}>
            {label}
          </span>
          <button
            className="knob-switch"
            type="button"
            role="switch"
            aria-checked={on}
            aria-labelledby={`${id}-name`}
            aria-describedby={meaning ? `${id}-help` : undefined}
            disabled={disabled}
            onClick={() => commit(!on)}
          >
            <span />
          </button>
        </div>
        {meaning && (
          <p className="knob-help" id={`${id}-help`}>
            {meaning}
          </p>
        )}
      </div>
    );
  }
  if (spec.type === "string" && spec.values.length > 0) {
    const current = String(value ?? spec.default);
    return (
      <div className="knob" data-kind="choice">
        <div className="knob-head">
          <span className="knob-name" id={`${id}-name`}>
            {label}
          </span>
        </div>
        {meaning && (
          <p className="knob-help" id={`${id}-help`}>
            {meaning}
          </p>
        )}
        {spec.values.length <= 4 ? (
          <fieldset className="knob-segments" aria-describedby={meaning ? `${id}-help` : undefined}>
            <legend className="sr-only">{label}</legend>
            {spec.values.map((option) => (
              <label key={option}>
                <input
                  type="radio"
                  name={`${id}-choice`}
                  value={option}
                  checked={option === current}
                  disabled={disabled}
                  onChange={() => option !== current && commit(option)}
                />
                <span>{propValue(t, option)}</span>
              </label>
            ))}
          </fieldset>
        ) : (
          <select
            className="knob-select"
            aria-labelledby={`${id}-name`}
            disabled={disabled}
            value={current}
            onChange={(event) => commit(event.target.value)}
          >
            {spec.values.map((option) => (
              <option key={option} value={option}>
                {propValue(t, option)}
              </option>
            ))}
          </select>
        )}
      </div>
    );
  }
  if (spec.type !== "number")
    return (
      <div className="knob">
        <div className="knob-head">
          <span className="knob-name">{label}</span>
          <span className="knob-value">{knobText(name, spec, value, t)}</span>
        </div>
      </div>
    );
  return (
    <NumberKnob
      id={id}
      name={name}
      label={label}
      meaning={meaning}
      spec={spec}
      value={Number(value ?? spec.default)}
      start={Number(start ?? spec.default)}
      disabled={disabled}
      commit={commit}
    />
  );
}

function NumberKnob({
  id,
  name,
  label,
  meaning,
  spec,
  value,
  start,
  disabled,
  commit,
}: {
  id: string;
  name: string;
  label: string;
  meaning: string | null;
  spec: NumberSpec;
  value: number;
  start: number;
  disabled: boolean;
  commit: (value: unknown) => void;
}) {
  const { t } = useMessages();
  const range = knobRange(spec, start);
  const [draft, setDraft] = useState<number | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const shown = draft ?? value;
  useEffect(() => () => clearTimeout(timer.current), []);
  const toSlider = (number: number) => {
    const clamped = Math.min(range.hi, Math.max(range.lo, number));
    if (range.hi === range.lo) return 0;
    return range.log
      ? (Math.log(clamped / range.lo) / Math.log(range.hi / range.lo)) * 1000
      : ((clamped - range.lo) / (range.hi - range.lo)) * 1000;
  };
  const fromSlider = (position: number) => {
    const k = position / 1000;
    const raw = range.log
      ? range.lo * (range.hi / range.lo) ** k
      : range.lo + (range.hi - range.lo) * k;
    const nice = spec.integer ? Math.round(significant(raw)) : significant(raw);
    return clean(Math.min(spec.max, Math.max(spec.min, nice)));
  };
  const send = (next: number) => {
    clearTimeout(timer.current);
    setDraft(null);
    if (next !== value) commit(next);
  };
  const text = knobText(name, spec, shown, t);
  const unit = units[name] ?? propUnit(t, name, spec.unit);
  // The value can also be typed: an exact number is faster than a drag for some knobs.
  const [typed, setTyped] = useState<string | null>(null);
  const commitTyped = () => {
    if (typed === null) return;
    const number = Number(typed);
    setTyped(null);
    if (typed.trim() === "" || !Number.isFinite(number)) return;
    const bounded = Math.min(spec.max, Math.max(spec.min, number));
    send(clean(spec.integer ? Math.round(bounded) : bounded));
  };
  const typedText = typed ?? String(shown);
  return (
    <div className="knob" data-kind="number">
      <div className="knob-head">
        <span className="knob-name" id={`${id}-name`}>
          {label}
        </span>
        <span className="knob-value tabular">
          <input
            className="knob-number"
            type="number"
            inputMode="decimal"
            min={spec.min}
            max={spec.max}
            step={spec.integer ? 1 : "any"}
            value={typedText}
            disabled={disabled}
            aria-labelledby={`${id}-name`}
            style={{ width: `${Math.max(2, typedText.length) + 0.5}ch` }}
            onChange={(event) => setTyped(event.target.value)}
            onBlur={commitTyped}
            onKeyDown={(event) => {
              if (event.key === "Enter") commitTyped();
              else if (event.key === "Escape") setTyped(null);
            }}
          />
          {unit && <span className="knob-unit">{unit}</span>}
        </span>
      </div>
      {meaning && (
        <p className="knob-help" id={`${id}-help`}>
          {meaning}
        </p>
      )}
      <div className="knob-control">
        <button
          className="knob-step"
          type="button"
          aria-label={t("play.knob.less", { name: label })}
          disabled={disabled || shown <= spec.min}
          onClick={() => send(knobStep(spec, shown, -1))}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M6 12H18" />
          </svg>
        </button>
        <span
          className="knob-track"
          style={
            {
              "--at": toSlider(shown) / 1000,
              "--start": toSlider(start) / 1000,
            } as CSSProperties
          }
        >
          <input
            id={`${id}-range`}
            type="range"
            min={0}
            max={1000}
            step={1}
            value={Math.round(toSlider(shown))}
            disabled={disabled}
            aria-labelledby={`${id}-name`}
            aria-describedby={meaning ? `${id}-help` : undefined}
            aria-valuetext={text}
            onChange={(event) => {
              const next = fromSlider(Number(event.target.value));
              setDraft(next);
              clearTimeout(timer.current);
              timer.current = setTimeout(() => send(next), 350);
            }}
            onPointerUp={() => draft !== null && send(draft)}
            onBlur={() => draft !== null && send(draft)}
          />
          <span className="knob-start" aria-hidden="true" />
        </span>
        <button
          className="knob-step"
          type="button"
          aria-label={t("play.knob.more", { name: label })}
          disabled={disabled || shown >= spec.max}
          onClick={() => send(knobStep(spec, shown, 1))}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M6 12H18M12 6V18" />
          </svg>
        </button>
      </div>
      {shown !== start && (
        <p className="knob-start-text">
          {t("play.knob.start", { value: knobText(name, spec, start, t) })}
        </p>
      )}
    </div>
  );
}

/**
 * The settings a Tune level lets the player change on one part: the level's tune controls,
 * else the settings the level sets on that part. Clients send the traffic and have none.
 * Settings of this kind of part come first; the server size comes last.
 * Null outside Tune levels, where the inspector shows every setting.
 */
export function tuneKnobs(
  level: {
    type: string;
    tuneControls?: { parts: Readonly<Record<string, readonly string[]>> } | null;
    given: {
      parts: readonly { id: string; type: string; props: Readonly<Record<string, unknown>> }[];
    };
  },
  id: string,
  spec: (type: string) => Pick<PartSpec, "family" | "props"> | undefined,
  tested: readonly string[] = [],
): readonly string[] | null {
  if (level.type !== "tune") return null;
  const controls = level.tuneControls;
  if (controls) return Object.hasOwn(controls.parts, id) ? (controls.parts[id] ?? []) : [];
  const part = level.given.parts.find((item) => item.id === id);
  const catalog = part ? spec(part.type) : undefined;
  if (!part || catalog?.family === "clients") return [];
  // The catalog may list settings in any order: known knobs keep the order of the meaning
  // list, then the rest by name, then the server size.
  const known = [...meanings];
  const rank = (key: string) =>
    serverKeys.includes(key)
      ? 10_000 + serverKeys.indexOf(key)
      : known.includes(key)
        ? known.indexOf(key)
        : 5_000;
  // A solution can change a catalog default that the starting board omits.
  return [...new Set([...Object.keys(part.props), ...tested])]
    .filter((key) => catalog?.props[key]?.editable !== false)
    .sort((a, b) => rank(a) - rank(b) || a.localeCompare(b));
}
const serverKeys = ["replicas", "vcpu", "ramGb", "diskGb", "nicMbps"];
