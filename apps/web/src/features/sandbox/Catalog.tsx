import { type BoardModel, partName } from "@cogore/board";
import { useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { type MessageKey, useMessages } from "../../lib/i18n";
import { partInfo, partTitle } from "../../lib/part-text";
import type { BoardApi } from "../board/Board";
import { partGlyph } from "../play/part-glyphs";

/** Catalog families in order, with their message keys. */
const families: Array<[string, MessageKey]> = [
  ["clients", "sandbox.family.clients"],
  ["services", "sandbox.family.services"],
  ["edge", "sandbox.family.edge"],
  ["network", "sandbox.family.network"],
  ["caches", "sandbox.family.caches"],
  ["relational", "sandbox.family.relational"],
  ["other-dbs", "sandbox.family.otherDbs"],
  ["storage", "sandbox.family.storage"],
  ["messaging", "sandbox.family.messaging"],
  ["processing", "sandbox.family.processing"],
  ["real-time", "sandbox.family.realTime"],
  ["hosts", "sandbox.family.hosts"],
  ["observability", "sandbox.family.observability"],
  ["security", "sandbox.family.security"],
  ["external", "sandbox.family.external"],
  ["ml", "sandbox.family.ml"],
  ["llm-and-agents", "sandbox.family.llm"],
  ["finance", "sandbox.family.finance"],
  ["chain", "sandbox.family.chain"],
];

/** Every part, by family. Tap one to add it, or drag it onto the board. */
export function Catalog({
  model,
  api,
  disabled,
  connectTo,
  onClose,
}: {
  model: BoardModel;
  api: { current: BoardApi | null };
  disabled: boolean;
  /** The selected part. A new part connects to it. */
  connectTo?: string | undefined;
  /** Phones show the catalog as a sheet with a close button. */
  onClose?: (() => void) | undefined;
}) {
  const { t } = useMessages();
  const [query, setQuery] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  // A sheet takes focus when it opens. On touch screens the heading takes it, so the
  // keyboard does not cover the parts.
  // biome-ignore lint/correctness/useExhaustiveDependencies: Only the first render of a sheet takes focus.
  useEffect(() => {
    if (!onClose) return;
    if (matchMedia("(pointer: fine)").matches) search.current?.focus({ preventScroll: true });
    else heading.current?.focus({ preventScroll: true });
  }, []);
  const words = query.trim().toLowerCase();
  const parts = [...model.catalog.values()].filter((part) => model.canAddPart(part.id));
  const matches = (id: string) =>
    !words ||
    // The English name also finds a part, so "redis" works in every language.
    `${partTitle(t, id)} ${partName(id)} ${partInfo(t, id) ?? ""}`.toLowerCase().includes(words);
  const groups = families
    .map(([family, key]) => ({
      family,
      name: t(key),
      items: parts.filter((part) => part.family === family && matches(part.id)),
    }))
    .filter((group) => group.items.length);
  return (
    <section className="catalog" aria-labelledby="catalog-title" data-board-add>
      <div className="panel-head">
        <h2 id="catalog-title" ref={heading} tabIndex={-1}>
          {t("sandbox.parts")}
        </h2>
        {onClose && (
          <button
            className="board-icon"
            type="button"
            aria-label={t("sandbox.closeParts")}
            onClick={onClose}
          >
            <Icon name="close" />
          </button>
        )}
      </div>
      <label className="catalog-search">
        <span className="sr-only">{t("sandbox.findPart")}</span>
        <Icon name="inspect" />
        <input
          ref={search}
          type="search"
          autoCapitalize="none"
          autoCorrect="off"
          spellCheck={false}
          enterKeyHint="search"
          placeholder={t("sandbox.findPartHint")}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
      </label>
      <p className="catalog-how">
        {connectTo ? t("sandbox.howConnect", { name: connectTo }) : t("sandbox.how")}
      </p>
      {groups.map((group, index) => (
        <details key={group.family} className="catalog-family" open={Boolean(words) || index === 0}>
          <summary>
            {group.name}
            <span className="tabular">{group.items.length}</span>
          </summary>
          <ul>
            {group.items.map((part) => (
              <li key={part.id}>
                <button
                  className="catalog-part"
                  type="button"
                  data-part-type={part.id}
                  disabled={disabled}
                  title={partInfo(t, part.id)}
                  onPointerDown={(event) => api.current?.drag(part.id, event.nativeEvent)}
                  onClick={() => api.current?.add(part.id)}
                >
                  <span className="catalog-glyph">
                    <svg viewBox="0 0 24 24" aria-hidden="true">
                      <path d={partGlyph(group.family)} />
                    </svg>
                  </span>
                  {partTitle(t, part.id)}
                </button>
              </li>
            ))}
          </ul>
        </details>
      ))}
      {!groups.length && (
        <p className="catalog-how">{t("sandbox.noPart", { query: query.trim() })}</p>
      )}
    </section>
  );
}
