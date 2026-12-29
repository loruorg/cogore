import { partName } from "@cogore/board";
import partHelp from "../../../../packages/content/text/en/parts.json";
import type { MessageKey, Translate } from "./i18n-core";
import { propertyName, propertyUnit, propertyValue } from "./property-labels";

/**
 * Part text in the page language: part names (`part.name.*`), descriptions (`part.info.*`),
 * dock card lines (`part.short.*`) and setting labels (`prop.*`). A part or setting that has
 * no message yet shows the English source text.
 */
const english: Readonly<Record<string, string>> = partHelp;

/** Unit words with a message. Symbols such as ms, GB and Mbps stay as they are. */
const unitKeys: Readonly<Record<string, string>> = {
  bytes: "bytes",
  billion: "billion",
  bits: "bits",
  "bits/item": "bitsPerItem",
  days: "days",
  hours: "hours",
  entries: "entries",
  "entries/s": "entriesPerS",
};

function lookup(t: Translate, key: string): string | undefined {
  const text = t(key as MessageKey);
  return text && text !== key ? text : undefined;
}

/** Sentences of a description. A decimal point ("0.5 vCPU") does not end a sentence. */
function sentences(text: string): string[] {
  return text
    .split(/(?<=[.!?])\s+|(?<=[。！？])/u)
    .map((item) => item.trim())
    .filter(Boolean);
}

/**
 * The one English line of a dock card. A short first sentence that only names the kind of
 * part ("An in-memory key-value store.") gives way to the next sentence that starts with
 * "It": "Answers repeated reads in under a millisecond."
 */
export function shortHelp(text: string): string {
  const all = sentences(text);
  const first = all[0] ?? text;
  const does = all.find((item) => /^It [a-z]/.test(item));
  if (does && /^An? /.test(first) && first.split(" ").length <= 7)
    return does.charAt(3).toUpperCase() + does.slice(4);
  return first;
}

/** The display name of a part type: "Redis cache", fr "Cache Redis". */
export function partTitle(t: Translate, type: string): string {
  return lookup(t, `part.name.${type}`) ?? partName(type);
}

/** What a part does, in one or two sentences. */
export function partInfo(t: Translate, type: string): string | undefined {
  return lookup(t, `part.info.${type}`) ?? english[type];
}

/** The one line of a dock card: what the part does. */
export function partLine(t: Translate, type: string): string | undefined {
  const line = lookup(t, `part.short.${type}`);
  if (line) return line;
  const info = lookup(t, `part.info.${type}`);
  if (info) return sentences(info)[0] ?? info;
  const text = english[type];
  return text ? shortHelp(text) : undefined;
}

/** The label of a part setting: "readQuorum" is "Read quorum", fr "Quorum de lecture". */
export function propName(t: Translate, key: string): string {
  return lookup(t, `prop.${key}`) ?? propertyName(key);
}

/** The label of a setting option: "round_robin" is "Round robin". */
export function propValue(t: Translate, value: string): string {
  return lookup(t, `prop.value.${value}`) ?? propertyValue(value);
}

/** The unit of a setting, with unit words in the page language. */
export function propUnit(
  t: Translate,
  key: string,
  unit: string | null | undefined,
): string | null {
  const value = propertyUnit(key, unit);
  const word = value ? unitKeys[value] : undefined;
  return (word && lookup(t, `prop.unit.${word}`)) || value;
}
