import type { CSSProperties } from "react";
import type { Translate } from "../../../lib/i18n";
import { bandRange, decades, formatQuantity, type LogDomain, logPosition } from "./scale";

/** Ticks of the ruler as one path: a long tick at each power of ten, short ticks between. */
export function tickPath(domain: LogDomain): string {
  const span = Math.max(1, domain.hi - domain.lo);
  let d = "";
  for (const power of decades(domain)) {
    const x = ((power - domain.lo) / span) * 1000;
    d += `M${x.toFixed(2)} 0V14`;
    if (power === domain.hi) break;
    for (let step = 2; step <= 9; step++) {
      const minor = ((power + Math.log10(step) - domain.lo) / span) * 1000;
      d += `M${minor.toFixed(2)} 0V${step === 5 ? 8 : 5}`;
    }
  }
  return d;
}

/**
 * What the Estimate ruler draws: ticks, the base line, the player's mark and, after Check, the
 * tolerance bands and the answer. The parent gives the box (interactive or still).
 */
export function RulerFace({
  domain,
  unit,
  value,
  check,
  t,
}: {
  domain: LogDomain;
  unit: string;
  value: number;
  /** After Check: the answer, its bands and whether the value passed. */
  check: { answer: number; bands: readonly number[]; pass: boolean } | null;
  t: Translate;
}) {
  const at = logPosition(value, domain);
  const answerAt = check ? logPosition(check.answer, domain) : 0;
  return (
    <>
      <svg className="pz-ticks" viewBox="0 0 1000 14" preserveAspectRatio="none" aria-hidden="true">
        <path d={tickPath(domain)} />
      </svg>
      <span className="pz-scale-line" aria-hidden="true" />
      {check &&
        [...check.bands]
          .sort((a, b) => b - a)
          .map((size, index) => {
            const [low, high] = bandRange(check.answer, size);
            const left = logPosition(low, domain);
            const width = Math.max(0.003, logPosition(high, domain) - left);
            return (
              <span
                key={size}
                className="pz-band"
                aria-hidden="true"
                style={
                  {
                    "--left": left,
                    "--width": width,
                    "--origin": `${((answerAt - left) / width) * 100}%`,
                    "--i": index,
                  } as CSSProperties
                }
              />
            );
          })}
      {check && (
        <span
          className="pz-true"
          aria-hidden="true"
          style={{ "--at": answerAt } as CSSProperties}
          data-side={answerAt > 0.72 ? "end" : answerAt < 0.28 ? "start" : undefined}
        >
          <span className="pz-true-flag tabular">
            {t("play.estimateAnswerMark")} · {formatQuantity(check.answer, unit, true)}
          </span>
        </span>
      )}
      <span
        className="pz-thumb"
        aria-hidden="true"
        style={{ "--at": at } as CSSProperties}
        data-mark={check ? (check.pass ? "pass" : "fail") : undefined}
        data-out={value > 0 && (at <= 0 || at >= 1) ? "true" : undefined}
      >
        <span className="pz-thumb-value tabular">{formatQuantity(value, unit, true)}</span>
      </span>
    </>
  );
}

/** The zoomed strip under the ruler: from 0.3 to 1.7 times the answer, linear. */
const stripPosition = (ratio: number) => (Math.min(1.7, Math.max(0.3, ratio)) - 0.3) / 1.4;

/**
 * After Check: the tolerance bands around the answer, zoomed so they can be read, and the
 * player's mark in them. A mark outside the strip sits at its edge with an arrow.
 */
export function BandStrip({
  value,
  answer,
  bands,
  pass,
}: {
  value: number;
  answer: number;
  bands: readonly number[];
  pass: boolean;
}) {
  const ratio = answer > 0 && Number.isFinite(value) ? value / answer : 0;
  const out = ratio < 0.3 ? "low" : ratio > 1.7 ? "high" : undefined;
  return (
    <div className="pz-strip" aria-hidden="true">
      {[...bands]
        .sort((a, b) => b - a)
        .map((size, index) => (
          <span
            key={size}
            className="pz-strip-band"
            style={
              {
                "--left": stripPosition(1 - size),
                "--width": stripPosition(1 + size) - stripPosition(1 - size),
                "--i": index,
              } as CSSProperties
            }
          >
            <span className="pz-strip-label tabular">±{Math.round(size * 100)}%</span>
          </span>
        ))}
      <span className="pz-strip-answer" />
      <span
        className="pz-strip-mark"
        data-mark={pass ? "pass" : "fail"}
        data-out={out}
        style={{ "--at": stripPosition(ratio) } as CSSProperties}
      />
    </div>
  );
}
