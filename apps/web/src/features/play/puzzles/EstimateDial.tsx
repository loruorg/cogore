import type { LevelText, WorkedStep } from "@cogore/schema";
import { type KeyboardEvent, type PointerEvent, useEffect, useId, useRef, useState } from "react";
import type { Translate } from "../../../lib/i18n";
import { Glyph } from "./Glyph";
import { LogAxis } from "./LogAxis";
import { BandStrip, RulerFace } from "./Ruler";
import {
  formatNumber,
  formatQuantity,
  type LogDomain,
  logValue,
  relativeError,
  roundValue,
  secondsPer,
  unitFor,
  unitText,
} from "./scale";
import { WorkedTerms } from "./WorkedTerms";

const percent = (value: number) => `${formatNumber(Math.round(value * 100), 6)}%`;

/** The verdict line of a checked estimate: "Within 10%" or "Off by 75%". */
export function estimateVerdict(
  value: number,
  answer: number,
  bands: readonly number[],
  pass: boolean,
  t: Translate,
): string {
  const error = relativeError(value, answer);
  const band = [...bands].sort((a, b) => a - b).find((size) => error <= size + 1e-12);
  return pass && band !== undefined
    ? t("play.estimateWithin", { percent: percent(band) })
    : t("play.estimateOff", { percent: percent(error) });
}

/**
 * The Estimate answer: a large number field with its unit and a log ruler with a
 * thumb, both in sync. After Check the answer, the tolerance bands and the worked steps show.
 */
export function EstimateDial({
  value,
  unit,
  answer,
  bands,
  domain,
  worked,
  words,
  change,
  disabled,
  pass,
  t,
}: {
  value: number;
  unit: string;
  /** The true answer. It shows only after Check. */
  answer: number;
  bands: readonly number[];
  domain: LogDomain;
  worked: readonly WorkedStep[];
  words: LevelText;
  change: (value: number) => void;
  disabled: boolean;
  /** The result of the last Check, or null before it. */
  pass: boolean | null;
  t: Translate;
}) {
  const id = useId();
  const scale = useRef<HTMLDivElement>(null);
  const [draft, setDraft] = useState<number | null>(null);
  const sent = useRef({ at: 0, timer: 0 });
  const shown = draft ?? value;
  const text = unitText(unit);
  useEffect(() => () => window.clearTimeout(sent.current.timer), []);

  // The ruler sends at most 10 values a second; the last one always arrives.
  const send = (next: number, final = false) => {
    window.clearTimeout(sent.current.timer);
    const wait = 100 - (performance.now() - sent.current.at);
    if (final || wait <= 0) {
      sent.current.at = performance.now();
      change(next);
    } else sent.current.timer = window.setTimeout(() => send(next, true), wait);
  };
  const fromPointer = (clientX: number) => {
    const box = scale.current?.getBoundingClientRect();
    if (!box || box.width <= 0) return shown;
    return roundValue(logValue((clientX - box.left) / box.width, domain));
  };
  const down = (event: PointerEvent<HTMLDivElement>) => {
    if (disabled || (event.pointerType === "mouse" && event.button !== 0)) return;
    // The press focuses the slider by itself, without a keyboard focus ring.
    event.currentTarget.setPointerCapture(event.pointerId);
    const next = fromPointer(event.clientX);
    setDraft(next);
    send(next);
  };
  const moveTo = (event: PointerEvent<HTMLDivElement>) => {
    if (draft === null || !event.currentTarget.hasPointerCapture(event.pointerId)) return;
    const next = fromPointer(event.clientX);
    setDraft(next);
    send(next);
  };
  const up = (event: PointerEvent<HTMLDivElement>) => {
    if (draft === null) return;
    if (event.currentTarget.hasPointerCapture(event.pointerId))
      event.currentTarget.releasePointerCapture(event.pointerId);
    send(draft, true);
    setDraft(null);
  };
  const key = (event: KeyboardEvent<HTMLDivElement>) => {
    if (disabled) return;
    const power = shown > 0 ? Math.log10(shown) : domain.lo;
    const steps: Record<string, number> = {
      ArrowRight: 0.1,
      ArrowUp: 0.1,
      ArrowLeft: -0.1,
      ArrowDown: -0.1,
      PageUp: 1,
      PageDown: -1,
    };
    let next: number | null = null;
    if (event.key in steps)
      next = 10 ** Math.min(domain.hi, Math.max(domain.lo, power + (steps[event.key] ?? 0)));
    else if (event.key === "Home") next = 10 ** domain.lo;
    else if (event.key === "End") next = 10 ** domain.hi;
    if (next === null) return;
    event.preventDefault();
    change(roundValue(next));
  };

  const check = pass === null ? null : { answer, bands, pass };
  return (
    <section
      className="puzzle-answer estimate-answer pz-estimate"
      aria-label={t("play.estimateAnswer")}
      data-checked={pass === null ? undefined : pass ? "pass" : "fail"}
    >
      <div className="pz-readout">
        <label className="pz-readout-label" htmlFor={id}>
          {t("play.estimateLabel", { unit: text })}
        </label>
        <div className="pz-field" data-mark={pass === null ? undefined : pass ? "pass" : "fail"}>
          <input
            id={id}
            type="number"
            inputMode="decimal"
            enterKeyHint="done"
            min="0"
            step="any"
            required
            disabled={disabled}
            value={Number.isFinite(shown) ? shown : ""}
            onChange={(event) =>
              change(event.target.value === "" ? Number.NaN : Number(event.target.value))
            }
          />
          <span className="pz-field-unit" aria-hidden="true">
            {unitFor(shown, unit)}
          </span>
        </div>
        {pass !== null && (
          <p className="pz-verdict" data-pass={pass ? "true" : "false"}>
            <Glyph name={pass ? "pass" : "fail"} />
            {estimateVerdict(value, answer, bands, pass, t)}
          </p>
        )}
      </div>
      <div className="pz-ruler" data-dragging={draft !== null || undefined}>
        <div
          ref={scale}
          className="pz-scale"
          role="slider"
          tabIndex={disabled ? -1 : 0}
          aria-label={t("play.estimateScale")}
          aria-orientation="horizontal"
          aria-valuemin={domain.lo}
          aria-valuemax={domain.hi}
          aria-valuenow={Number((shown > 0 ? Math.log10(shown) : domain.lo).toFixed(2))}
          aria-valuetext={formatQuantity(shown, unit, true)}
          aria-disabled={disabled || undefined}
          onPointerDown={down}
          onPointerMove={moveTo}
          onPointerUp={up}
          onPointerCancel={up}
          onKeyDown={key}
        >
          <RulerFace domain={domain} unit={unit} value={shown} check={check} t={t} />
        </div>
        <LogAxis domain={domain} unit={unit} />
        {secondsPer(unit) === null && (
          <span className="pz-ruler-unit" aria-hidden="true">
            {text}
          </span>
        )}
        {pass !== null && Number.isFinite(value) && (
          <BandStrip value={value} answer={answer} bands={bands} pass={pass} />
        )}
      </div>
      <p className="pz-help">{t("play.estimateHelp")}</p>
      {pass !== null && (
        <div className="pz-worked">
          <WorkedTerms steps={worked} words={words} t={t} />
        </div>
      )}
    </section>
  );
}
