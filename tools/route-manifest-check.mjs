import { readFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

export function checkRoutes(source, manifest, contracts) {
  const contractFunctions =
    contracts === undefined
      ? undefined
      : new Map(
          [...contracts.matchAll(/pub\s+(?:async\s+)?fn\s+(\w+)[^{]*\{([\s\S]*?)\n\}/g)].map(
            (match) => [match[1], match[2].includes("ApiError::NotImplemented")],
          ),
        );
  const failures = [],
    actual = new Map(),
    expected = new Map();
  const clean = source.replace(/\/\/[^\n]*|\/\*[\s\S]*?\*\//g, "");
  for (const match of clean.matchAll(/\.route\(\s*"([^"]+)"\s*,/g)) {
    let depth = 1,
      end = match.index + match[0].length;
    const start = end;
    for (; end < clean.length && depth; end++) {
      if (clean[end] === "(") depth++;
      else if (clean[end] === ")") depth--;
    }
    const body = clean.slice(start, end - 1);
    let count = 0;
    for (const handler of body.matchAll(
      /\b(get|post|put|patch|delete|head|options)\s*\(\s*(crate::[\w:]+)/g,
    )) {
      const key = `${handler[1]} ${match[1]}`;
      if (actual.has(key)) failures.push(`Duplicate route: ${key}`);
      actual.set(key, handler[2]);
      count++;
    }
    if (!count) failures.push(`Cannot read route handler: ${match[1]}`);
  }
  for (const row of manifest) {
    const route =
      row.path === "/robots.txt" ||
      [
        "/u/{handle}",
        "/u/{handle}/preview.png",
        "/s/{id}",
        "/embed/{id}",
        "/{locale}/s/{id}",
        "/{locale}/embed/{id}",
        "/d/{n}",
        "/{locale}/d/{n}",
      ].includes(row.path) ||
      (row.tag === "public-pages" &&
        ["/daily", "/daily/{n}", "/{locale}/daily", "/{locale}/daily/{n}"].includes(row.path)) ||
      row.path.startsWith("/v1/")
        ? row.path
        : `/v1${row.path}`;
    const key = `${row.method.toLowerCase()} ${route}`;
    if (expected.has(key)) failures.push(`Duplicate manifest operation: ${key}`);
    expected.set(key, row);
    const handler = actual.get(key);
    const contractName = handler?.startsWith("crate::routes::")
      ? handler.slice("crate::routes::".length)
      : undefined;
    const stub =
      contractName !== undefined &&
      (contractFunctions ? contractFunctions.get(contractName) : true);
    if (contractName !== undefined && contractFunctions && !contractFunctions.has(contractName))
      failures.push(`Missing contract handler: ${handler}`);
    if (!handler) failures.push(`Manifest operation has no route: ${key}`);
    else if (stub && row.implementation === "implemented")
      failures.push(`Stub marked implemented: ${key}`);
    else if (!stub && ["pending", "stub"].includes(row.implementation))
      failures.push(`Wired handler marked pending: ${key}`);
    if (!["pending", "stub", "partial", "implemented"].includes(row.implementation))
      failures.push(`Invalid implementation state: ${key}`);
  }
  for (const key of actual.keys())
    if (!expected.has(key)) failures.push(`Route missing from manifest: ${key}`);
  if (!actual.size || !expected.size) failures.push("The route contract is empty.");
  return failures;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = process.argv.slice(2);
  if (args.some((arg) => !arg.startsWith("--root=")))
    throw new Error("Unknown route check option.");
  const root = path.resolve(args.find((arg) => arg.startsWith("--root="))?.slice(7) ?? ".");
  const [source, json, contracts] = await Promise.all([
    readFile(path.join(root, "crates/api/src/routing.rs"), "utf8"),
    readFile(path.join(root, "crates/api/contract-routes.json"), "utf8"),
    readFile(path.join(root, "crates/api/src/routes.rs"), "utf8"),
  ]);
  const failures = checkRoutes(source, JSON.parse(json), contracts);
  if (failures.length) {
    console.error(failures.join("\n"));
    process.exitCode = 1;
  } else console.log("Route methods, paths and implementation states match the manifest.");
}
