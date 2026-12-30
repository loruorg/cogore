import init from "sql.js";
import wasm from "sql.js/dist/sql-wasm.wasm?url&inline";
import type { Note } from "./cards.ts";
import { exportPackage } from "./export.ts";

/** Build only: makes an Anki package with no browser. The module holds its own WebAssembly. */
export async function buildPackage(notes: readonly Note[], now: number) {
  const bytes = Buffer.from(wasm.slice(wasm.indexOf(",") + 1), "base64");
  const wasmBinary = new Uint8Array(bytes).buffer;
  return exportPackage(await init({ wasmBinary }), notes, now);
}
