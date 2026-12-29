import { type KeyToken, keyTokens, macGlyphs, platformBindings } from "@cogore/board";
import { Fragment } from "react";
import type { MessageKey, Translate } from "../../lib/i18n";

type Layout = ReadonlyMap<string, string> | null;

function word(token: KeyToken, t: Translate) {
  return "word" in token ? t(`keys.${token.word}` as MessageKey) : token.text;
}

/** One binding as plain text, such as "Ctrl+Shift+Z". For search and live messages. */
export function bindingWords(binding: string, mac: boolean, layout: Layout, t: Translate) {
  return keyTokens(binding, mac, layout)
    .map((token) => word(token, t))
    .join(mac ? " " : "+");
}

/** All keys of a command as text: "Ctrl+Z or Ctrl+Y". Empty when it has no key. */
export function comboWords(
  bindings: readonly string[],
  mac: boolean,
  layout: Layout,
  t: Translate,
) {
  return platformBindings(bindings, mac)
    .map((binding) => bindingWords(binding, mac, layout, t))
    .join(` ${t("keys.or")} `);
}

/**
 * The keys of a command as key caps. macOS shows its glyphs with the word for screen
 * readers; other systems show words.
 */
export function KeyCombo({
  bindings,
  mac,
  layout = null,
  t,
}: {
  bindings: readonly string[];
  mac: boolean;
  layout?: Layout;
  t: Translate;
}) {
  const shown = platformBindings(bindings, mac);
  if (shown.length === 0) return <span className="key-none">{t("keys.noKey")}</span>;
  return (
    <span className="key-combo">
      {shown.map((binding, index) => (
        <Fragment key={binding}>
          {index > 0 && <span className="key-or">{t("keys.or")}</span>}
          <kbd className="key-chord">
            {keyTokens(binding, mac, layout).map((token, part) => {
              const glyph = mac && "word" in token ? macGlyphs[token.word] : undefined;
              return (
                // biome-ignore lint/suspicious/noArrayIndexKey: The parts of one chord keep their order.
                <kbd className="key-cap" key={part}>
                  {glyph ? (
                    <>
                      <span aria-hidden="true">{glyph}</span>
                      <span className="sr-only">{word(token, t)}</span>
                    </>
                  ) : (
                    word(token, t)
                  )}
                </kbd>
              );
            })}
          </kbd>
        </Fragment>
      ))}
    </span>
  );
}
