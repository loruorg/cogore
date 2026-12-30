import { amount, bytes, num } from "@cogore/study/drill";

/** One input of a calculator. `value` is the start value. */
export interface Field {
  id: string;
  label: string;
  unit?: string;
  value: number;
  min: number;
  max: number;
  /** Fixed choices show as a select. */
  choices?: readonly { value: number; label: string }[];
}
export type Values = Readonly<Record<string, number>>;
export interface Row {
  label: string;
  value: string;
}
export interface Result {
  /** The first row is the answer. */
  rows: readonly [Row, ...Row[]];
  /** The arithmetic with the present numbers. */
  steps: readonly string[];
}
export interface Tool {
  /** The path: `/tools/{id}`. */
  id: string;
  /** The H1 and, with " | Cogore", the page title. */
  title: string;
  /** 120 to 155 characters. */
  description: string;
  lead: string;
  fields: readonly Field[];
  calculate(values: Values): Result;
  /** Markdown with TeX math, in the format of a lesson. */
  text: string;
  /** Input sets for the table of worked examples. The other fields keep their start value. */
  examples: readonly { name: string; values: Values }[];
  faq: readonly { question: string; answer: string }[];
  lessons: readonly string[];
  labs: readonly string[];
}

export const startValues = (tool: Tool): Record<string, number> =>
  Object.fromEntries(tool.fields.map(({ id, value }) => [id, value]));

/** The values with each input inside its limits. A missing or wrong input takes the start value. */
export function cleanValues(tool: Tool, input: Readonly<Record<string, number | undefined>>) {
  return Object.fromEntries(
    tool.fields.map(({ id, value, min, max, choices }) => {
      const given = input[id];
      if (given === undefined || !Number.isFinite(given)) return [id, value];
      if (choices) return [id, choices.some((choice) => choice.value === given) ? given : value];
      return [id, Math.min(max, Math.max(min, given))];
    }),
  );
}

export { amount, bytes, num };
/** Gigabytes: 2.68 GB, 344 GB, 1.2 TB. */
export const gigabytes = (value: number): string =>
  value >= 1e12 ? amount(value / 1e12, "TB") : bytes(value);
export const dollars = (value: number): string => amount(value, "USD");
