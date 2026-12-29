/// <reference lib="webworker" />
import { cacheBundle, cachedBundle, checkRegistry } from "./cache";
import { historyRegistry } from "./registry.generated";
import type { HistoryRegistry } from "./types";

export { historyResponse } from "./cache";
export { historyRegistry } from "./registry.generated";

/** Mount before current precache. This cache is never removed by current build cleanup. */
export function installHistoryMessages(
  scope: ServiceWorkerGlobalScope,
  registry: HistoryRegistry = historyRegistry,
): void {
  checkRegistry(registry);
  const installs = new Map<string, Promise<void>>();
  scope.addEventListener("message", (event) => {
    const input: unknown = event.data;
    if (
      !input ||
      typeof input !== "object" ||
      !("type" in input) ||
      input.type !== "COGORE_HISTORY"
    )
      return;
    const data = input as { type: string; action?: unknown; version?: unknown; key?: unknown };
    const port = event.ports[0];
    if (!port) return;
    const work = (async () => {
      if (
        Object.keys(input).sort().join(",") !== "action,key,type,version" ||
        data.version !== registry.version ||
        !["support", "status", "install"].includes(String(data.action))
      )
        throw Error("history.unavailable");
      if (data.action === "support") return { version: registry.version, ready: true };
      const entry = registry.entries.find((item) => item.key === data.key);
      if (!entry) throw Error("history.unavailable");
      if (data.action === "install") {
        let pending = installs.get(entry.key);
        if (!pending) {
          pending = cacheBundle(entry, scope.location.origin).finally(() =>
            installs.delete(entry.key),
          );
          installs.set(entry.key, pending);
        }
        await pending;
      }
      return { version: registry.version, ready: await cachedBundle(entry, scope.location.origin) };
    })();
    event.waitUntil(
      work
        .then(
          (value) => port.postMessage({ ok: true, value }),
          () => port.postMessage({ ok: false, error: "history.unavailable" }),
        )
        .finally(() => port.close()),
    );
  });
}
