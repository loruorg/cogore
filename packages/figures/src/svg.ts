import type { Vec2 } from "./iso";

/**
 * Path precision: steps per view-box unit. A quarter unit is under half a pixel at every
 * size the figures show, and it keeps the markup about a tenth smaller than tenths.
 */
const Q = 4;

/**
 * A compact path: the first point absolute, the next points relative, so most numbers are
 * short. Points snap to a fixed grid, so the error does not add up along the path.
 */
export function pathOf(points: readonly Vec2[], closed = false): string {
  const first = points[0];
  if (!first) return "";
  let atX = Math.round(first[0] * Q);
  let atY = Math.round(first[1] * Q);
  let text = `M${num(atX / Q)} ${num(atY / Q)}`;
  for (let i = 1; i < points.length; i++) {
    const point = points[i] as Vec2;
    const x = Math.round(point[0] * Q);
    const y = Math.round(point[1] * Q);
    const dx = (x - atX) / Q;
    const dy = (y - atY) / Q;
    atX = x;
    atY = y;
    const sx = num(dx);
    const sy = num(dy);
    // A "-" always starts a new number; a "." does only after a number that has one.
    const joined = sy[0] === "-" || (sy[0] === "." && sx.includes("."));
    text += `l${sx}${joined ? "" : " "}${sy}`;
  }
  return closed ? `${text}z` : text;
}

/** Shortest form: no trailing zeros, no leading zero before the point. */
const num = (value: number) => {
  if (value === 0) return "0";
  const text = String(Math.round(value * 1000) / 1000);
  return text.replace(/^(-?)0\./, "$1.");
};

/** Reads a path written by `pathOf` back into absolute points (used by the live code). */
export function pointsOf(d: string): [number, number][] {
  const points: [number, number][] = [];
  const number = "(-?(?:\\d+\\.?\\d*|\\.\\d+))";
  const pattern = new RegExp(`([Ml])\\s*${number}[\\s,]*${number}`, "g");
  let x = 0;
  let y = 0;
  for (const match of d.matchAll(pattern)) {
    const dx = Number(match[2]);
    const dy = Number(match[3]);
    if (match[1] === "M") {
      x = dx;
      y = dy;
    } else {
      x += dx;
      y += dy;
    }
    points.push([Math.round(x * 1000) / 1000, Math.round(y * 1000) / 1000]);
  }
  return points;
}

const entities: Record<string, string> = {
  "&": "&amp;",
  "<": "&lt;",
  ">": "&gt;",
  '"': "&quot;",
};

/** Escapes text for an attribute or a text node. */
export function escapeText(value: string): string {
  return value.replace(/[&<>"]/g, (char) => entities[char] ?? char);
}

export type Attrs = Record<string, string | number | boolean | undefined>;

export function attrs(values: Attrs): string {
  let text = "";
  for (const [name, value] of Object.entries(values)) {
    if (value === undefined || value === false) continue;
    text += value === true ? ` ${name}` : ` ${name}="${escapeText(String(value))}"`;
  }
  return text;
}

export function el(tag: string, values: Attrs, children = ""): string {
  return children || tag === "g" || tag === "text"
    ? `<${tag}${attrs(values)}>${children}</${tag}>`
    : `<${tag}${attrs(values)}/>`;
}
