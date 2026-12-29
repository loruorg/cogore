export * from "./cards.ts";
export * from "./export.ts";
export * from "./import.ts";
export * from "./render.ts";
export * from "./text.ts";

export async function sqlite() {
  const [{ default: init }, { default: wasm }] = await Promise.all([
    import("sql.js"),
    import("sql.js/dist/sql-wasm-browser.wasm?url"),
  ]);
  return init({ locateFile: () => wasm });
}
