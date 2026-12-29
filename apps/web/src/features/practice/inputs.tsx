import { amount, num, readAnswer } from "@cogore/study/drill";
import { type Card, scaleFor, shuffle } from "@cogore/study/session";
import { useState } from "react";
import { Icon } from "../../components/Icon";
import { feedback } from "../../lib/feedback";
import type { Translate } from "../../lib/i18n";
import { Html } from "../interview/Html";

export function Slider({
  answer,
  tolerance,
  unit,
  typed,
  change,
  t,
}: {
  answer: number;
  tolerance: number;
  unit: string;
  typed: string;
  change: (text: string) => void;
  t: Translate;
}) {
  const scale = scaleFor(answer, tolerance);
  const value = readAnswer(typed, unit);
  const position = value === undefined ? scale.steps / 2 : scale.positionOf(value);
  return (
    <div className="estimate">
      <input
        type="range"
        aria-label={t("practice.estimate")}
        min={0}
        max={scale.steps}
        value={position}
        aria-valuetext={amount(value ?? scale.valueAt(position), unit, 6)}
        onChange={(event) => change(String(scale.valueAt(event.target.valueAsNumber)))}
        onPointerDown={(event) => {
          if (!typed) change(String(scale.valueAt(position)));
          event.currentTarget.focus();
        }}
      />
      <div>
        <span>{num(scale.min)}</span>
        {scale.log && <span>{t("practice.log")}</span>}
        <span>{num(scale.max)}</span>
      </div>
    </div>
  );
}

export function Pairs({
  pairs,
  seed,
  picked,
  pick,
  done,
  t,
}: {
  pairs: Card[];
  seed: string;
  picked: number[];
  pick: (value: number[]) => void;
  done: boolean;
  t: Translate;
}) {
  const [active, setActive] = useState<number>();
  const size = pairs.length;
  const mixed = shuffle(size, seed);
  const choose = (index: number) => {
    feedback("pick");
    const side = index < size;
    if (active === undefined || active < size === side) {
      setActive(active === index ? undefined : index);
      return;
    }
    const left = side ? index : active;
    const right = (side ? active : index) - size;
    pick(pairs.map((_, i) => (i === left ? right : picked[i] === right ? -1 : (picked[i] ?? -1))));
    setActive(undefined);
  };
  return (
    <div className="practice-pairs">
      {pairs.flatMap((card, i) => {
        const right = pairs[mixed[i] ?? 0];
        return [card.front, right?.back ?? ""].map((html, side) => {
          const index = i + side * size;
          const pair = side ? picked.indexOf(i) : (picked[i] ?? -1) >= 0 ? i : -1;
          const ok = pair >= 0 && mixed[picked[pair] ?? -1] === pair;
          return (
            <button
              type="button"
              key={side ? `back:${right?.key}` : `front:${card.key}`}
              data-option={index}
              className="question-option"
              aria-pressed={active === index}
              data-mark={done ? (ok ? "right" : "wrong") : undefined}
              onClick={() => choose(index)}
              disabled={done}
            >
              <span>
                {pair >= 0 ? (
                  <>
                    <span className="sr-only">
                      {t("practice.pairNumber", { number: pair + 1 })}
                    </span>
                    <span aria-hidden="true">{pair + 1}</span>
                  </>
                ) : null}
                {done && <Icon name={ok ? "pass" : "fail"} />}
              </span>
              <Html html={html} />
            </button>
          );
        });
      })}
    </div>
  );
}
