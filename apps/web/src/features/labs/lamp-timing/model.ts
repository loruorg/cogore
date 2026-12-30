export type Lamp = "A" | "B";
export const other = (first: Lamp) => (first === "A" ? "B" : "A");
export const change = 1000;
export const error = 50;
export const lampAt = (time: number, first: Lamp) => (time < change ? first : other(first));

export function atTone(time: number, first: Lamp) {
  const start = lampAt(time - error, first);
  return start === lampAt(time + error, first) ? start : "?";
}
