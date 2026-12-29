import assert from "node:assert/strict";

/** Type-only declarations for the fixed module ABI checked by the build loader. */
export function pathModuleDeclaration(kind, typeImport) {
  assert.ok(["core", "labs", "grade"].includes(kind), "Unknown Path module slot.");
  assert.match(typeImport, /^(?:\.\/|\.\.\/)+path-private-types$/);
  const type = { core: "PathCoreModule", labs: "PathLabModule", grade: "PathGradeModule" }[kind];
  const host = { labs: "WasmPathHost", grade: "WasmPathGradeHost" }[kind];
  return (
    "// Generated type-only view of the checked Path module ABI.\n" +
    `import type { ${type} } from ${JSON.stringify(typeImport)};\n` +
    `declare const init: ${type}["default"];\n` +
    `export declare const sim_version: ${type}["sim_version"];\n` +
    (host ? `export declare const ${host}: ${type}[${JSON.stringify(host)}];\n` : "") +
    "export default init;\n"
  );
}
