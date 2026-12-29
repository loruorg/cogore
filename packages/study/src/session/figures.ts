import { gradeAnswer } from "../drill/answer.ts";
import type { Question } from "../lesson/schema.ts";

export type Meter = NonNullable<Extract<Question, { kind: "number" }>["figure"]>;

/** One sample per choice. The text also works on a review card and without scripts. */
export function samples(choices: readonly string[]) {
  return choices.flatMap((choice) => {
    const parts = /^([\p{L}\p{N}][\p{L}\p{N} %:./-]*) · (\d+(?:\.\d+)?)(?: ([\w%/]+))?$/u.exec(
      choice,
    );
    if (!parts) return [];
    const [, label = "", amount = "", unit = ""] = parts;
    return [{ label, amount, unit, value: Number(amount) }];
  });
}

export function meterScale(figure: Meter, unit: string) {
  const max = figure.kind === "blocks" ? figure.max : unit === "%" || unit === "percent" ? 100 : 1;
  const step = figure.step ?? max / 1000;
  const ticks = Math.round(max / step);
  const valueAt = (tick: number) =>
    Number((step * Math.max(0, Math.min(ticks, tick))).toPrecision(12));
  const positionOf = (value: number) => Math.max(0, Math.min(ticks, Math.round(value / step)));
  return { max, step, ticks, valueAt, positionOf };
}

export function figureError(question: Question): string | undefined {
  if (question.kind === "number" && question.figure) {
    if (question.figure.kind === "share" && !["", "%", "percent"].includes(question.unit ?? ""))
      return "Use percent or % for a percentage. Leave the unit empty for a fraction.";
    const { max, step, ticks, valueAt, positionOf } = meterScale(
      question.figure,
      question.unit ?? "",
    );
    if (ticks < 10 || ticks > 2000 || Math.abs(step * ticks - max) > max * 1e-10)
      return "Use 10 to 2000 equal steps to fill the scale.";
    if (
      question.answer < 0 ||
      question.answer > max ||
      gradeAnswer(valueAt(positionOf(question.answer)), question) !== "right"
    )
      return "The scale must reach a correct answer.";
  }
  if (question.kind === "choice" && question.figure) {
    const data = samples(question.choices);
    if (data.length !== question.choices.length || data.some((p) => !Number.isFinite(p.value)))
      return "Write each sample as label · value with an optional unit.";
    if (new Set(data.map((p) => p.label)).size !== data.length)
      return "Give each sample a different label.";
    if (new Set(data.map((p) => p.unit)).size > 1) return "Use the same unit for each sample.";
    if (new Set(data.map((p) => p.value)).size < 2)
      return "The plot needs at least two distinct values.";
  }
}
