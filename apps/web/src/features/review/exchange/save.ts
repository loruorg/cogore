import type { Imported } from "@cogore/study/exchange";
import { type Change, saveRows } from "../../../state/study";
import type { CardRow } from "../../../state/study-review";

const identity = (front: string, guid?: string) => (guid ? `guid:${guid}` : `front:${front}`);
export function planImport(rows: ReadonlyMap<string, CardRow>, cards: Imported[], keep: boolean) {
  const existing = new Map<string, string>();
  for (const [key, row] of rows)
    if (row.own && row.imported) existing.set(identity(row.own.front, row.imported.guid), key);
  const unique = new Map(cards.map((card) => [identity(card.front, card.guid), card]));
  const updated = [...unique.keys()].filter((key) => existing.has(key)).length;
  return {
    examples: [...unique.entries()].slice(0, 3),
    added: unique.size - updated,
    updated,
    save() {
      const changes: Change[] = [];
      const added = new Date().toISOString();
      for (const [id, { front, back, schedule, ...imported }] of unique) {
        const key = existing.get(id) ?? `own:import:${crypto.randomUUID()}`;
        const value: CardRow = {
          added,
          ...rows.get(key),
          own: { front, back },
          imported,
          ...(keep && schedule ? { schedule } : {}),
        };
        changes.push({ kind: "local", key, value });
      }
      return saveRows(changes);
    },
  };
}
