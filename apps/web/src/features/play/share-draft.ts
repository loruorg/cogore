import type { ApiTypes } from "../../lib/api";

type AuthoredSnapshot = Omit<
  Extract<ApiTypes["RunShareSource"], { type: "snapshot" }>,
  "type" | "lab"
>;

/** The server resolves the same authored level used by the Play run. */
export function authoredShareDraft(
  snapshot: AuthoredSnapshot,
  dailyNumber?: number,
): Extract<ApiTypes["ShareCreate"], { kind: "run" | "daily" }> {
  const source: ApiTypes["RunShareSource"] = { type: "snapshot", ...snapshot };
  const common = { source, theme: null, locale: null, public: false, title: null, turnstile: null };
  return dailyNumber === undefined
    ? { ...common, kind: "run" }
    : { ...common, kind: "daily", dailyNumber };
}
