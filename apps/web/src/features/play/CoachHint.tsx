import { type CauseStep, MetricSchema } from "@cogore/schema";
import { useEffect, useMemo, useState } from "react";
import * as v from "valibot";
import { type ApiTypes, api, mutation } from "../../lib/api";
import { accountsEnabled } from "../../lib/features";
import { useMessages } from "../../lib/i18n";
import { usePlayer } from "../../state/player";
import { Turnstile } from "../auth/Turnstile";

type HintRequest = Omit<ApiTypes["HintRequest"], "turnstile">;
/** Coach answers per board summary, so a report that opens again sends no new request. */
const answers = new Map<string, ApiTypes["Hint"]>();
const bound = (value: number) => Number.isFinite(value) && Math.abs(value) <= 1e15;

/**
 * The board summary for the coach (15.5): part types and counts, the post-mortem steps
 * and the written tiers seen. No labels typed by the player. Null when the server
 * would reject the summary (more than 500 parts).
 */
export function coachRequest(
  levelRef: string,
  parts: readonly { id: string; type: string }[],
  postmortem: readonly CauseStep[],
  hintTier: number,
): HintRequest | null {
  if (parts.length === 0 || parts.length > 500) return null;
  const types = new Map(parts.map((part) => [part.id, part.type]));
  const counts = new Map<string, number>();
  for (const part of parts) counts.set(part.type, (counts.get(part.type) ?? 0) + 1);
  return {
    levelRef,
    parts: [...counts].map(([partType, count]) => ({ partType, count })),
    postmortem: postmortem
      .filter(
        (step) => v.is(MetricSchema, step.metric) && bound(step.value) && bound(step.threshold),
      )
      .slice(0, 100)
      .map((step) => ({
        metric: step.metric,
        value: step.value,
        threshold: step.threshold,
        partType: (step.partId && types.get(step.partId)) || null,
      })),
    tiersSeen: [1, 2, 3].filter((tier) => tier <= hintTier),
  };
}

/**
 * The coach hint in a failed report, online only (JEV-12b). A signed-in player gets it at
 * once. A guest asks first, then passes the bot check. Offline, errors and written
 * fallbacks show nothing: the Hint button keeps the three written tiers.
 */
export function CoachHint({
  request,
  hasPart,
  show,
}: {
  request: HintRequest | null;
  /** True when the board has a part of this type. */
  hasPart: (type: string) => boolean;
  /** "Show me": move the camera to the first part of this type. */
  show: (type: string) => void;
}) {
  const { t } = useMessages();
  const signedIn = Boolean(usePlayer());
  const body = useMemo(() => (request ? JSON.stringify(request) : ""), [request]);
  const [hint, setHint] = useState<ApiTypes["Hint"] | null>(() => answers.get(body) ?? null);
  const [failed, setFailed] = useState(false);
  const [asked, setAsked] = useState(false);
  const [proof, setProof] = useState("");
  const [online] = useState(() => typeof navigator === "undefined" || navigator.onLine);
  useEffect(() => {
    if (!accountsEnabled || !online || !body || answers.has(body) || (!signedIn && !proof)) return;
    let cancelled = false;
    void api
      .POST("/v1/hints", {
        ...mutation,
        signal: AbortSignal.timeout(20_000),
        body: { ...(JSON.parse(body) as HintRequest), turnstile: signedIn ? null : proof },
      })
      .then((response) => {
        if (cancelled) return;
        if (response.response.ok && response.data?.source === "coach") {
          if (answers.size > 20) answers.clear();
          answers.set(body, response.data);
          setHint(response.data);
        } else setFailed(true);
      })
      .catch(() => {
        if (!cancelled) setFailed(true);
      });
    return () => {
      cancelled = true;
    };
  }, [body, online, signedIn, proof]);
  if (!accountsEnabled || !online || !request) return null;
  if (hint) {
    const focus = hint.focusPartType;
    return (
      <section className="report-coach" aria-labelledby="report-coach-title">
        <h3 id="report-coach-title">{t("play.coach")}</h3>
        <p>{hint.hint}</p>
        {focus && hasPart(focus) && (
          <button className="btn btn-text" type="button" onClick={() => show(focus)}>
            {t("play.showMe")}
          </button>
        )}
      </section>
    );
  }
  if (signedIn || failed) return null;
  return asked ? (
    <div className="report-coach">
      <Turnstile onToken={setProof} />
    </div>
  ) : (
    <button className="btn btn-text report-coach-ask" type="button" onClick={() => setAsked(true)}>
      {t("play.askCoach")}
    </button>
  );
}
