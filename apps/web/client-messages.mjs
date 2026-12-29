/**
 * The client message catalogs carry only the figure words that React islands use.
 *
 * A page built on the server puts the words of its figures into the card HTML and into
 * `data-fx-texts`, so the browser does not need their `figures.*` keys. Islands draw only
 * the kinds listed here: the brief figure of a level, the map chapter figures, the failed
 * part of a test report and the challenge stage strip. A data set word
 * (`figures.<kind>.<set>.<word>`) is never read on the client.
 * `src/features/figures/client-kinds.test.ts` checks this list against the island code.
 */
export const CLIENT_FIGURE_KINDS = Object.freeze([
  // Map chapters and the brief of Light and Metal levels.
  "one-machine",
  "caching",
  "many-machines",
  "queues",
  "failure",
  "copies",
  "partitions",
  "planet",
  "rack",
  "datacenter",
  "chip",
  // Concept figures in level briefs.
  "tail",
  "timeout",
  "lease",
  "outbox",
  "lookup",
  "disk",
  "restore",
  "probes",
  "canary",
  "streams",
  "bill",
  "docs",
  "approval",
  "envelope",
  "reader",
  "batch",
  "skew",
  "decode",
  "embed",
  // Test report and challenge stage flow.
  "failed",
  "stages",
]);

const kinds = new Set(CLIENT_FIGURE_KINDS);

/** True when a message key goes into the client catalog. */
export function clientMessage(key) {
  if (!key.startsWith("figures.")) return true;
  const parts = key.split(".");
  return parts.length === 3 && kinds.has(parts[1]);
}

const catalog = /[\\/]packages[\\/]i18n[\\/]messages[\\/][a-z]{2}\.json$/;

/** Vite plugin: removes the other `figures.*` keys from catalogs in client bundles. */
export function clientMessages() {
  return {
    name: "cogore-client-messages",
    enforce: "pre",
    transform(code, id, options) {
      const server = options?.ssr ?? this.environment?.config?.consumer === "server";
      if (server || !catalog.test(id.split("?")[0])) return null;
      const texts = JSON.parse(code);
      const kept = Object.fromEntries(Object.entries(texts).filter(([key]) => clientMessage(key)));
      return { code: JSON.stringify(kept), map: null };
    },
  };
}
