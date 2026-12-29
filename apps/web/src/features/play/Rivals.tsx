import { useEffect, useState } from "react";
import { type ApiTypes, api, result } from "../../lib/api";
import { accountsEnabled } from "../../lib/features";
import { type Translate, useMessages } from "../../lib/i18n";
import { metricValue } from "../../lib/metrics";
import { usePlayer } from "../../state/player";
import "./rivals.css";

type LevelRivals = ApiTypes["LevelRivals"];

/** One line per rival: "@ana: 38 USD/mo. You: 41 USD/mo." Empty until both passed. */
export function rivalLines(
  data: LevelRivals | null,
  t: Translate,
): { userId: string; text: string }[] {
  if (!data?.me) return [];
  const mine = metricValue("cost", data.me.costUsdMonth);
  return data.items.map((rival) => ({
    userId: rival.userId,
    text: t("rivals.row", {
      handle: rival.handle,
      cost: metricValue("cost", rival.costUsdMonth),
      mine,
    }),
  }));
}

/**
 * RET-18: the player's rivals on this level, by best monthly cost. Only a signed-in player
 * who is online asks; guests, offline play, errors and an empty list show nothing.
 * A new upload (the outbox event) can add the player's own best, so it asks again then.
 */
export function ReportRivals({ levelRef }: { levelRef: string }) {
  const { t } = useMessages();
  const player = usePlayer();
  const userId = accountsEnabled ? (player?.id ?? null) : null;
  const [found, setFound] = useState<{ key: string; value: LevelRivals } | null>(null);
  const [revision, setRevision] = useState(0),
    [online, setOnline] = useState(true);
  useEffect(() => {
    const changed = () => setRevision((value) => value + 1);
    const network = () => setOnline(navigator.onLine);
    network();
    document.addEventListener("cogore:outbox", changed);
    window.addEventListener("online", network);
    window.addEventListener("offline", network);
    return () => {
      document.removeEventListener("cogore:outbox", changed);
      window.removeEventListener("online", network);
      window.removeEventListener("offline", network);
    };
  }, []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: Each upload can add the player's own best.
  useEffect(() => {
    if (!userId || !online || levelRef.startsWith("daily:")) return;
    let current = true;
    const key = `${userId}:${levelRef}`;
    void api
      .GET("/v1/levels/{id}/rivals", {
        params: { path: { id: levelRef } },
        cache: "no-store",
        signal: AbortSignal.timeout(10_000),
      })
      .then(result)
      .then((value) => {
        if (current) setFound({ key, value });
      })
      .catch(() => {
        if (current) setFound(null);
      });
    return () => {
      current = false;
    };
  }, [userId, online, levelRef, revision]);
  const data = found?.key === `${userId}:${levelRef}` ? found.value : null;
  const lines = rivalLines(data, t);
  if (!userId || !online || lines.length === 0) return null;
  return (
    <section className="report-rivals" aria-labelledby="report-rivals-title">
      <h3 id="report-rivals-title">{t("rivals.title")}</h3>
      <ul>
        {lines.map((line) => (
          <li key={line.userId}>{line.text}</li>
        ))}
      </ul>
    </section>
  );
}
