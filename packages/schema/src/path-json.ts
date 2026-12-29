import * as v from "valibot";
import type { PathSelection, PathSpec } from "../generated/content.js";
import { PathSelectionSchema, PathSpecSchema } from "../generated/validators.js";
import { canonicalJsonInteger } from "./path-number-token.js";

export const MAX_PATH_INPUT_BYTES = 2 * 1024 * 1024;
export const MAX_PATH_JSON_DEPTH = 32;
export const MAX_PATH_OBJECT_FIELDS = 32;
export const MAX_PATH_ARRAY_ITEMS = 256;

// Count UTF-8 without allocating an encoded copy. A lone UTF-16 surrogate has
// no matching UTF-8 input and must not become a replacement character silently.
function checkBytes(input: string): number {
  let bytes = 0;
  for (let at = 0; at < input.length; at++) {
    const code = input.charCodeAt(at);
    if (code < 0x80) bytes++;
    else if (code < 0x800) bytes += 2;
    else if (code >= 0xd800 && code <= 0xdbff) {
      const low = input.charCodeAt(++at);
      if (!(low >= 0xdc00 && low <= 0xdfff)) throw new SyntaxError("Invalid Unicode input.");
      bytes += 4;
    } else {
      if (code >= 0xdc00 && code <= 0xdfff) throw new SyntaxError("Invalid Unicode input.");
      bytes += 3;
    }
    if (bytes > MAX_PATH_INPUT_BYTES) throw new RangeError("JSON input exceeds 2 MiB.");
  }
  return bytes;
}

/** Internal shared guard. The closed model keeps its own field bounds. */
export function parseLabIntegerJson(input: string, arrayLimit: 256 | 4096): unknown {
  if (arrayLimit !== 256 && arrayLimit !== 4096) throw new RangeError("Invalid model array bound.");
  let normalizedBytes = checkBytes(input);
  const output: string[] = [];
  let written = 0;
  let at = 0;
  const whitespace = () => {
    while (at < input.length && " \t\r\n".includes(input[at] ?? "")) at++;
  };
  const take = (expected: string) => {
    whitespace();
    if (input[at++] !== expected) throw new SyntaxError("Invalid JSON input.");
  };
  const string = () => {
    const start = at;
    take('"');
    while (at < input.length) {
      const char = input[at++];
      if (char === '"') {
        const decoded: unknown = JSON.parse(input.slice(start, at));
        if (typeof decoded !== "string") throw new SyntaxError("Invalid JSON string.");
        checkBytes(decoded);
        return decoded;
      }
      if (char === "\\") at++;
    }
    throw new SyntaxError("Unclosed JSON string.");
  };
  const value = (depth: number): void => {
    whitespace();
    const char = input[at];
    if (char === "{" || char === "[") {
      if (depth >= MAX_PATH_JSON_DEPTH) throw new RangeError("JSON nesting exceeds its bound.");
      at++;
      whitespace();
      const end = char === "{" ? "}" : "]";
      if (input[at] === end) {
        at++;
        return;
      }
      const keys = new Set<string>();
      let items = 0;
      for (;;) {
        if (char === "{") {
          whitespace();
          if (keys.size === MAX_PATH_OBJECT_FIELDS)
            throw new RangeError("JSON object fields exceed their bound.");
          const key = string();
          if (keys.has(key)) throw new SyntaxError("JSON object field is repeated.");
          keys.add(key);
          take(":");
        }
        if (char === "[" && ++items > arrayLimit)
          throw new RangeError("JSON array items exceed their bound.");
        value(depth + 1);
        whitespace();
        if (input[at] === end) {
          at++;
          return;
        }
        take(",");
      }
    }
    if (char === '"') {
      string();
      return;
    }
    const start = at;
    while (at < input.length && !",]} \t\r\n".includes(input[at] ?? "")) at++;
    if (at === start) throw new SyntaxError("Invalid JSON value.");
    const token = input.slice(start, at);
    if (/^[-0-9]/.test(token)) {
      const exact = canonicalJsonInteger(token);
      normalizedBytes += exact.length - token.length;
      if (normalizedBytes > MAX_PATH_INPUT_BYTES * 4)
        throw new RangeError("Normalized JSON exceeds its bound.");
      output.push(input.slice(written, start), exact);
      written = at;
    }
  };
  value(0);
  whitespace();
  if (at !== input.length) throw new SyntaxError("Trailing JSON input.");
  // The built-in parser owns full JSON syntax. The scan above runs first so
  // duplicate keys and bounds are checked before a parsed tree is allocated.
  output.push(input.slice(written));
  return JSON.parse(output.join("")) as unknown;
}

/** Raw wire-shape checks only. The trusted compiler owns graph and edit policy. */
export function parsePathSpecJson(input: string): PathSpec {
  const spec = v.parse(
    PathSpecSchema,
    parseLabIntegerJson(input, MAX_PATH_ARRAY_ITEMS),
  ) as PathSpec;
  // The only signed numeric fields become Rust i32. Match their integer zero
  // after typed checks; unsigned negative zero has already been rejected.
  for (const node of spec.nodes) {
    if (node.position) {
      if (Object.is(node.position.latMicrodegrees, -0)) node.position.latMicrodegrees = 0;
      if (Object.is(node.position.lonMicrodegrees, -0)) node.position.lonMicrodegrees = 0;
    }
  }
  return spec;
}

/** Use this before JSON.parse can discard repeated control fields. */
export function parsePathSelectionJson(input: string): PathSelection {
  return v.parse(
    PathSelectionSchema,
    parseLabIntegerJson(input, MAX_PATH_ARRAY_ITEMS),
  ) as PathSelection;
}
