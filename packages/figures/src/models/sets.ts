/**
 * Data sets: one figure kind can teach several sub-concepts, each with its own numbers and
 * modes. A card names its set as page data: `"set"` or `"set:mode"` (the mode it starts in).
 * The build writes `data-set` and `data-mode` on the drawing; the live code reads them back.
 */
export interface SetRef {
  id: string;
  mode: number;
}

/** The set and start mode named by page data, or the fallback set in its last mode. */
export function setRef(
  data: unknown,
  sets: Readonly<Record<string, { modes: readonly unknown[] }>>,
  fallback: string,
): SetRef {
  const [name = "", raw] = typeof data === "string" ? data.split(":") : [];
  const id = name in sets ? name : fallback;
  const count = sets[id]?.modes.length ?? 1;
  const asked = raw === undefined ? count - 1 : Number(raw);
  const mode = Number.isInteger(asked) && asked >= 0 && asked < count ? asked : count - 1;
  return { id, mode };
}

/** The attributes that carry a set to the live code. */
export function setAttrs(ref: SetRef): Record<string, string | number> {
  return { "data-set": ref.id, "data-mode": ref.mode };
}

/** Live side: the set and mode a drawing was built with. */
export function readSet(
  svg: SVGSVGElement,
  sets: Readonly<Record<string, { modes: readonly unknown[] }>>,
  fallback: string,
): SetRef {
  const id = svg.dataset.set ?? "";
  return setRef(svg.dataset.mode === undefined ? id : `${id}:${svg.dataset.mode}`, sets, fallback);
}
