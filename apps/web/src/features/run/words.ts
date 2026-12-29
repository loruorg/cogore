import type { MessageKey } from "@cogore/i18n";
import { fill } from "../../lib/fill";
import { day } from "./model";

type Key = Extract<MessageKey, `run.${string}`>;
export type Text = (key: Key, values?: Record<string, string | number>) => string;
export function readWords(root: HTMLElement): Text {
  const words = JSON.parse(root.dataset.words ?? "{}") as Record<Key, string>;
  return (key, values) => (values ? fill(words[key], values) : words[key]);
}
const integers = new Intl.NumberFormat("en", { maximumFractionDigits: 0 });
export const number = (n: number) => integers.format(n);
export const dollars = (t: Text, cents: number) => t("run.dollars", { n: number(cents / 100) });
export const percent = (fraction: number) => Math.round(100 * fraction);
export function timestamp(t: Text, minute: number) {
  const pad = (n: number) => String(n).padStart(2, "0");
  return t("run.time", {
    d: day(minute),
    time: `${pad(Math.floor(minute / 60) % 24)}:${pad(minute % 60)}`,
  });
}
