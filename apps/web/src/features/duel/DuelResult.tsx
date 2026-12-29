import { formatNumber, type Locale, type MessageKey } from "@cogore/i18n";
import type { BoardSnapshot, CorePack } from "@cogore/schema";
import { useEffect, useState } from "react";
import { type ApiTypes, api } from "../../lib/api";
import type { Translate } from "../../lib/i18n";
import { useCountUp } from "../map/useCountUp";
import { TraceAvatar } from "../ranks/avatar";
import { loadCore } from "./content";
import { type Duel, finalBoard, outcomeOf, ratingChange, sides, signed } from "./data";
import { OutcomeGlyph } from "./glyphs";
import { MiniBoard } from "./MiniBoard";

const outcomeKeys: Record<ReturnType<typeof outcomeOf>, MessageKey> = {
  won: "duel.result.won",
  lost: "duel.result.lost",
  draw: "duel.result.draw",
  cancelled: "duel.result.cancelled",
  pending: "duel.result.pending",
};

/** The rating change as a signed number that counts up from 0. */
function Delta({ value }: { value: number }) {
  const shown = useCountUp(value, 700);
  return (
    <span className="duel-delta tabular" data-sign={Math.sign(value)} aria-hidden="true">
      {signed(shown)}
    </span>
  );
}

type Load =
  | { state: "loading" }
  | { state: "missing" }
  | { state: "error" }
  | { state: "ready"; duel: Duel; replay: ApiTypes["DuelReplay"] | null; pack: CorePack | null };

/**
 * One finished duel: the outcome, then both players in one shared grid (7.8). Each row
 * (player, board, score, rating) lines up across the two columns; a missing value keeps
 * its slot.
 */
export function DuelResult({
  id,
  initial,
  me,
  t,
  locale,
  back,
}: {
  id: string;
  initial: Duel | null;
  me: string;
  t: Translate;
  locale: Locale;
  back: () => void;
}) {
  const [load, setLoad] = useState<Load>({ state: "loading" });
  useEffect(() => {
    const abort = new AbortController();
    void (async () => {
      const read = initial
        ? { response: { ok: true, status: 200 }, data: initial }
        : await api.GET("/v1/duels/{id}", { params: { path: { id } }, signal: abort.signal });
      if (abort.signal.aborted) return;
      if (!read.data) {
        setLoad({ state: read.response.status === 404 ? "missing" : "error" });
        return;
      }
      const duel = read.data;
      const [replay, pack] = await Promise.all([
        duel.status === "finished"
          ? api
              .GET("/v1/duels/{id}/replay", { params: { path: { id } }, signal: abort.signal })
              .then((response) => response.data ?? null)
              .catch(() => null)
          : Promise.resolve(null),
        loadCore().catch(() => null),
      ]);
      if (!abort.signal.aborted) setLoad({ state: "ready", duel, replay, pack });
    })().catch(() => {
      if (!abort.signal.aborted) setLoad({ state: "error" });
    });
    return () => abort.abort();
  }, [id, initial]);
  if (load.state !== "ready")
    return (
      <section className="duel-result">
        <p className="duel-quiet" role={load.state === "error" ? "alert" : "status"}>
          {t(
            load.state === "loading"
              ? "duel.result.loading"
              : load.state === "missing"
                ? "duel.result.missing"
                : "duel.result.failed",
          )}
        </p>
        <button type="button" className="btn btn-text" onClick={back}>
          {t("duel.result.back")}
        </button>
      </section>
    );
  const { duel, replay, pack } = load;
  const outcome = outcomeOf(duel, me);
  const { mine, other } = sides(duel, me);
  const players = [mine, other];
  const change = ratingChange(mine);
  return (
    <section className="duel-result" aria-labelledby="duel-result-title">
      <div className="duel-result-head" data-outcome={outcome}>
        <span className="duel-outcome-mark" aria-hidden="true">
          <OutcomeGlyph outcome={outcome} />
        </span>
        <div className="duel-result-words">
          <h2 id="duel-result-title" className="duel-outcome">
            {t(outcomeKeys[outcome])}
          </h2>
          <p className="duel-quiet duel-result-rating">
            {change
              ? t("duel.result.rating", {
                  before: formatNumber(change.before, locale),
                  after: formatNumber(change.after, locale),
                  change: signed(change.delta),
                })
              : duel.ratingStatus === "review" || duel.ratingStatus === "pending"
                ? t("duel.result.ratingPending")
                : t("duel.result.unrated")}
          </p>
        </div>
        {change && <Delta value={change.delta} />}
      </div>
      <div className="duel-sides">
        {players.map((player, index) => {
          const side = index === 0 ? "mine" : "other";
          const board = player
            ? finalBoard(replay?.players.find((item) => item.userId === player.userId)?.replay)
            : null;
          const playerChange = ratingChange(player);
          return (
            <section
              key={side}
              className="duel-side"
              data-winner={player && duel.winnerId === player.userId ? "true" : undefined}
              style={{ "--i": index } as React.CSSProperties}
              aria-label={player?.handle ?? t("duel.result.noPlayer")}
            >
              <h3 className="duel-side-player">
                {player && <TraceAvatar id={player.userId} />}
                <span>{player?.handle ?? t("duel.result.noPlayer")}</span>
                {index === 0 && <span className="duel-you">{t("duel.you")}</span>}
                {player && duel.winnerId === player.userId && (
                  <span className="duel-winner">
                    <OutcomeGlyph outcome="won" />
                    {t("duel.result.winner")}
                  </span>
                )}
              </h3>
              <div className="duel-side-board">
                {board && pack ? (
                  <MiniBoard
                    board={board as BoardSnapshot}
                    pack={pack}
                    label={t("duel.result.boardOf", { handle: player?.handle ?? "" })}
                    priceTable={pack.levels[duel.levelRef]?.spec.priceTable}
                  />
                ) : (
                  <p className="duel-quiet">{t("duel.result.noBoard")}</p>
                )}
              </div>
              <p className="duel-side-row">
                <span>{t("duel.result.score")}</span>
                <span className="tabular">
                  {typeof player?.score === "number" ? formatNumber(player.score, locale) : "-"}
                </span>
              </p>
              <p className="duel-side-row">
                <span>{t("duel.result.ratingLabel")}</span>
                <span className="tabular">
                  {playerChange
                    ? `${formatNumber(playerChange.after, locale)} (${signed(playerChange.delta)})`
                    : player
                      ? formatNumber(Math.round(player.ratingBefore), locale)
                      : "-"}
                </span>
              </p>
            </section>
          );
        })}
      </div>
      <button type="button" className="btn btn-text" onClick={back}>
        {t("duel.result.back")}
      </button>
    </section>
  );
}
