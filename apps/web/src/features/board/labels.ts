import { formatNumber, type Locale, localeTags, type MessageKey } from "@cogore/i18n";
import type { Translate } from "../../lib/i18n";
import { partTitle } from "../../lib/part-text";
import { type BoardLabels, boardLabelDefaults } from "./Board";
import { type ConnectionLabels, connectionLabelDefaults } from "./ConnectionFields";

const commandKeys: Record<string, MessageKey> = {
  add: "play.command.add",
  connect: "play.command.connect",
  inspect: "play.command.inspect",
  undo: "board.undo",
  redo: "board.redo",
  duplicate: "board.duplicate",
  delete: "board.deletePart",
  frame: "board.fit",
  help: "board.keyboardHelp",
  escape: "play.command.escape",
  export: "board.export",
  snapshot: "board.saveLocal",
  selectAll: "board.selectAll",
};

/** Counted nouns from the `board.<noun>.<plural form>` keys. */
export function boardCount(t: Translate, locale: Locale): BoardLabels["count"] {
  const rules = new Intl.PluralRules(localeTags[locale]);
  // Zero has its own key: in some locales the "one" form also covers zero.
  return (noun, count) =>
    t(`board.${noun}.${count === 0 ? "zero" : rules.select(count)}` as MessageKey, {
      count: formatNumber(count, locale),
    });
}

/** Board chrome text from the message catalog (the `board.` keys). */
export function boardLabels(t: Translate, locale: Locale): BoardLabels {
  const text = Object.fromEntries(
    Object.keys(boardLabelDefaults).map((key) => [key, t(`board.${key}` as MessageKey)]),
  ) as typeof boardLabelDefaults;
  const connection = Object.fromEntries(
    Object.keys(connectionLabelDefaults).map((key) => [
      key,
      t(`board.connection.${key}` as MessageKey),
    ]),
  ) as ConnectionLabels;
  return {
    ...text,
    count: boardCount(t, locale),
    partTitle: (type) => partTitle(t, type),
    commandTitle: (id) => {
      const key = commandKeys[id];
      return key ? t(key) : id;
    },
    connection,
  };
}
