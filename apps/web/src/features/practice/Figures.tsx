import { amount, readAnswer } from "@cogore/study/drill";
import { type Meter, meterScale, samples } from "@cogore/study/session";
import { Icon } from "../../components/Icon";
import { feedback } from "../../lib/feedback";
import type { Translate } from "../../lib/i18n";

interface MeterProps {
  figure: Meter;
  unit: string;
  typed: string;
  change(value: string): void;
  labelledBy: string;
  t: Translate;
}

/** This scale is part of the problem. Its bounds and steps do not depend on the answer. */
export function AnswerMeter({ figure, unit, typed, change, labelledBy, t }: MeterProps) {
  const { max, ticks, step, valueAt, positionOf } = meterScale(figure, unit);
  const value = readAnswer(typed, unit);
  const tick = positionOf(value ?? 0);
  const adjust = (step: number) => {
    feedback("pick");
    change(String(valueAt(tick + step)));
  };
  const blocks = figure.kind === "blocks" && ticks <= 40 ? ticks : 10;
  const percent = (100 * tick) / ticks;
  const current = amount(valueAt(tick), unit, 8);
  return (
    <div className="answer-meter" data-figure={figure.kind}>
      {figure.kind === "share" && (
        <svg className="meter-share" viewBox="0 0 100 100" aria-hidden="true">
          <circle cx="50" cy="50" r="43" />
          <circle
            cx="50"
            cy="50"
            r="43"
            pathLength="100"
            strokeDasharray={`${percent} 100`}
            transform="rotate(-90 50 50)"
          />
          <text x="50" y="56" textAnchor="middle">
            {Number(percent.toPrecision(4))}%
          </text>
        </svg>
      )}
      <button
        type="button"
        aria-label={t("practice.subtract", { step: amount(step, unit, 8) })}
        disabled={tick === 0}
        onClick={() => adjust(-1)}
      >
        −
      </button>
      <div className="meter-body">
        <div className="meter-track" aria-hidden="true">
          <div className="meter-fill" style={{ transform: `scaleX(${tick / ticks})` }} />
          {Array.from({ length: blocks - 1 }, (_, i) => (
            <i key={String((i + 1) / blocks)} style={{ left: `${(100 * (i + 1)) / blocks}%` }} />
          ))}
        </div>
        <input
          type="range"
          min={0}
          max={ticks}
          value={tick}
          step={1}
          aria-labelledby={labelledBy}
          aria-describedby={`${labelledBy}-help`}
          aria-valuetext={current}
          onPointerDown={() => {
            feedback("pick");
            if (value === undefined) change("0");
          }}
          onKeyDown={(e) => {
            if (
              !e.repeat &&
              [
                "ArrowLeft",
                "ArrowRight",
                "ArrowUp",
                "ArrowDown",
                "PageUp",
                "PageDown",
                "Home",
                "End",
              ].includes(e.key)
            ) {
              feedback("pick");
              if (value === undefined) change("0");
            }
          }}
          onChange={(e) => change(String(valueAt(e.currentTarget.valueAsNumber)))}
        />
        <div className="meter-labels" aria-hidden="true">
          <span>0</span>
          <span>{amount(max, unit, 8)}</span>
        </div>
      </div>
      <button
        type="button"
        aria-label={t("practice.add", { step: amount(step, unit, 8) })}
        disabled={tick === ticks}
        onClick={() => adjust(1)}
      >
        +
      </button>
      <output className="sr-only">{typed ? current : ""}</output>
    </div>
  );
}

interface PlotProps {
  kind: "curve" | "trace";
  choices: string[];
  picked: number | undefined;
  pick(index: number): void;
  mark(index: number): "right" | "wrong" | "rest" | undefined;
  done: boolean;
  t: Translate;
}

/** Each point owns the full column around it, including the label. */
export function Plot({ kind, choices, picked, pick, mark, done, t }: PlotProps) {
  const data = samples(choices);
  const values = data.map((p) => p.value);
  const low = kind === "trace" ? 0 : Math.min(...values);
  const high = Math.max(...values);
  const ratio = (n: number) => (n - low) / (high - low || 1);
  const y = (value: number) => 82 - ratio(value) * 64;
  const curve = kind === "curve";
  return (
    <div className="question-plot" data-figure={kind}>
      {curve && (
        <svg aria-hidden="true" viewBox="0 0 100 100" preserveAspectRatio="none">
          <polyline
            fill="none"
            stroke="currentColor"
            strokeWidth="3"
            vectorEffect="non-scaling-stroke"
            points={data
              .map(({ value }, i) => `${(100 * (i + 0.5)) / data.length},${y(value)}`)
              .join(" ")}
          />
        </svg>
      )}
      {data.map((p, i) => {
        const state = mark(i);
        return (
          <button
            key={p.label}
            type="button"
            data-option={i}
            aria-keyshortcuts={String(i + 1)}
            aria-pressed={picked === i}
            data-mark={state}
            className="plot-sample"
            disabled={done}
            onClick={() => pick(i)}
          >
            <span className="plot-key">
              <span aria-hidden="true">{i + 1}</span>
              <span className="sr-only">{t("practice.shortcut", { key: i + 1 })}</span>
            </span>
            <span className="plot-name">{p.label}</span>
            {curve ? (
              <span className="plot-dot" aria-hidden="true" style={{ top: `${y(p.value)}%` }} />
            ) : (
              <span className="plot-rail" aria-hidden="true">
                <span style={{ width: `${100 * ratio(p.value)}%` }} />
              </span>
            )}
            <span className="plot-value">
              {p.amount} {p.unit}
            </span>
            {state === "right" && <Icon name="pass" label={t("placement.isRight")} />}
            {state === "wrong" && <Icon name="fail" label={t("placement.isWrong")} />}
          </button>
        );
      })}
    </div>
  );
}
