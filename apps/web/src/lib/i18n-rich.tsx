import { localeTags } from "@cogore/i18n";
import { Fragment, type ReactNode } from "react";
import type { Locale } from "./i18n";

const token = /(\{[a-zA-Z][a-zA-Z0-9_]*\})/;

/** Puts a node where `{name}` stands in a message. A name without a node stays as text. */
export function withNodes(text: string, nodes: Record<string, ReactNode>): ReactNode {
  const out: ReactNode[] = [];
  let position = 0;
  for (const part of text.split(token)) {
    const name = part.startsWith("{") ? part.slice(1, -1) : undefined;
    out.push(
      <Fragment key={position++}>
        {name !== undefined && Object.hasOwn(nodes, name) ? nodes[name] : part}
      </Fragment>,
    );
  }
  return out;
}

/** A date and time in the page language. English keeps the browser format. */
export function dateText(value: string | number | Date, locale: Locale): string {
  return new Date(value).toLocaleString(locale === "en" ? undefined : localeTags[locale]);
}
