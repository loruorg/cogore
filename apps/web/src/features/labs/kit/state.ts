/** The order of the fields is part of the link format. Reject the whole link on a bad field. */
export interface Field<T> {
  example: T;
  valid(value: unknown): value is T;
}

export interface Experiment<T> extends Field<T> {
  second(values: T, firstMet: boolean): boolean;
}

/** Evaluate the next task against the same typed settings that a shared link restores. */
export function challenge<T extends unknown[]>(
  schema: Field<T>,
  second: (values: T, firstMet: boolean) => boolean,
): Experiment<T> {
  return { ...schema, second };
}

export function between(min: number, max: number, step = 1): Field<number> {
  return {
    example: min,
    valid: (value): value is number =>
      typeof value === "number" &&
      value >= min &&
      value <= max &&
      (!step || Math.abs((value - min) / step - Math.round((value - min) / step)) < 1e-7),
  };
}

export function oneOf<const T extends number | string | boolean | null>(...items: T[]): Field<T> {
  const example = items[0];
  if (example === undefined) throw new Error("Give the control at least one choice.");
  return { example, valid: (v): v is T => items.some((item) => item === v) };
}
export const flag = oneOf(true, false);
export function list<T>(item: Field<T>, min: number, max = min): Field<T[]> {
  return {
    example: Array<T>(min).fill(item.example),
    valid: (v): v is T[] =>
      Array.isArray(v) && v.length >= min && v.length <= max && v.every(item.valid),
  };
}
type Values<T extends Field<unknown>[]> = { [K in keyof T]: T[K]["example"] };
export function fields<T extends Field<unknown>[]>(...items: T): Field<Values<T>> {
  return {
    example: items.map((item) => item.example) as Values<T>,
    valid: (v): v is Values<T> =>
      Array.isArray(v) && v.length === items.length && items.every((item, i) => item.valid(v[i])),
  };
}
export function checked<T>(
  field: Field<T>,
  check: (v: T) => boolean,
  example: NoInfer<T> = field.example,
): Field<T> {
  return { example, valid: (v): v is T => field.valid(v) && check(v) };
}

const prefix = "#v1:";
export function encode(id: string, values: unknown) {
  const bytes = new TextEncoder().encode(JSON.stringify([id, values]));
  return (
    prefix +
    btoa(String.fromCharCode(...bytes))
      .replaceAll("+", "-")
      .replaceAll("/", "_")
      .replace(/=+$/, "")
  );
}

export function decode<T>(id: string, field: Field<T>, hash: string): T | undefined {
  if (!hash.startsWith(prefix) || hash.length > 2048) return;
  const code = hash.slice(prefix.length);
  if (!/^[A-Za-z0-9_-]+$/.test(code)) return;
  try {
    const raw = atob(code.replaceAll("-", "+").replaceAll("_", "/"));
    const data: unknown = JSON.parse(
      new TextDecoder("utf-8", { fatal: true }).decode(
        Uint8Array.from(raw, (c) => c.charCodeAt(0)),
      ),
    );
    if (
      Array.isArray(data) &&
      data.length === 2 &&
      data[0] === id &&
      field.valid(data[1]) &&
      encode(id, data[1]) === hash
    )
      return data[1];
  } catch {
    // A truncated, foreign or old address opens the default experiment.
  }
  return;
}

export const snapshots = new WeakMap<
  HTMLElement,
  {
    code(): string;
    second(firstMet: boolean): boolean;
    line?(): string;
    restored: boolean;
  }
>();

// Native number inputs return numbers even when the field accepts only a few stops.
type Reading<T> = T extends number ? number : T extends (infer U)[] ? Reading<U>[] : T;

/** Restore before the controls are built. No events, XP, or sound on opening a link. */
export function bind<T extends unknown[]>(
  stage: HTMLElement,
  fields: Experiment<T>,
  read: () => {
    [K in keyof T]: Reading<T[K]>;
  },
  restore: (values: NoInfer<T>) => void,
  line?: () => string,
) {
  const id = stage.dataset.lab ?? "";
  const state = stage.closest("[data-lab-page],[data-lab-embed]")
    ? // WordPress adds its own code to the address of a frame.
      decode(id, fields, location.hash.replace(/#\?secret=\w+$/u, ""))
    : undefined;
  if (state !== undefined) restore(state);
  snapshots.set(stage, {
    code: () => encode(id, read()),
    second(firstMet) {
      const values = read();
      return fields.valid(values) && fields.second(values, firstMet);
    },
    line,
    restored: state !== undefined,
  });
  return state !== undefined;
}
