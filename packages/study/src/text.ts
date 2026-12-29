import * as v from "valibot";

/** Shared text rules of the study content. */
export const slug = v.pipe(
  v.string(),
  v.regex(/^[a-z0-9]+(?:-[a-z0-9]+)*$/u, "Use lower case words joined by hyphens."),
  v.maxLength(48),
);
export const text = (max: number, min = 1) =>
  v.pipe(
    v.string(),
    v.transform((value) => value.trim()),
    v.minLength(min),
    v.maxLength(max),
  );
export const list = <T extends v.GenericSchema>(item: T, min: number, max: number) =>
  v.pipe(v.array(item), v.minLength(min), v.maxLength(max));
