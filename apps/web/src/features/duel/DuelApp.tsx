import { createDuelConnection, type DuelConnection, type DuelEvent } from "@cogore/api-client/duel";
import { formatNumber, type Locale, type MessageKey } from "@cogore/i18n";
import type { CorePack, LevelText } from "@cogore/schema";
import { useCallback, useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { type ApiTypes, api, mutation } from "../../lib/api";
import { feedback } from "../../lib/feedback";
import { type Translate, useMessages } from "../../lib/i18n";
import { metricName } from "../../lib/metrics";
import type { SoundName } from "../../lib/sound";
import { getPlayer, loadPlayer, usePlayer } from "../../state/player";
import { AccountControl } from "../auth/AccountControl";
import { useCountUp } from "../map/useCountUp";
import { TraceAvatar } from "../ranks/avatar";
import { loadCore, loadText } from "./content";
import { DuelBoard } from "./DuelBoard";
import { DuelResult } from "./DuelResult";
import {
  clockOffset,
  clockText,
  currentRating,
  type Duel,
  type Outcome,
  openDuel,
  outcomeOf,
  ratingChange,
  secondsLeft,
  sides,
  signed,
} from "./data";
import { GhostGlyph, OutcomeGlyph, usePageVisible } from "./glyphs";
import "./duel.css";

type Meters = ApiTypes["DuelMeters"];
type Stage =
  | { kind: "lobby"; notice?: MessageKey }
  | {
      kind: "queued";
      window: number | null;
      since: number;
      ghost: { id: string; rating: number } | null;
    }
  | { kind: "match"; duel: Duel }
  | { kind: "judging"; duel: Duel | null }
  | { kind: "result"; id: string; duel: Duel | null };

const outcomeKeys: Record<ReturnType<typeof outcomeOf>, MessageKey> = {
  won: "duel.history.won",
  lost: "duel.history.lost",
  draw: "duel.history.draw",
  cancelled: "duel.history.cancelled",
  pending: "duel.history.open",
};

const resultSound = {
  won: "win",
  lost: "lose",
  draw: "near",
  cancelled: "leave",
  pending: "done",
} as const satisfies Record<Outcome, SoundName>;

function useOnline() {
  const [online, setOnline] = useState(() => navigator.onLine);
  useEffect(() => {
    const update = () => setOnline(navigator.onLine);
    window.addEventListener("online", update);
    window.addEventListener("offline", update);
    return () => {
      window.removeEventListener("online", update);
      window.removeEventListener("offline", update);
    };
  }, []);
  return online;
}

function useNow(on: boolean) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!on) return;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [on]);
  return now;
}

/** Why the queue said no. A refusal does not change on a retry. */
function refusal(status: number): MessageKey {
  if (status === 401) return "duel.notice.signedOut";
  if (status === 403) return "duel.notice.matchmakingOff";
  if (status === 501 || status === 503) return "duel.notice.closed";
  return "duel.notice.failed";
}

function setQuery(id: string | null) {
  const query = id ? `?id=${encodeURIComponent(id)}` : "";
  if (location.search !== query)
    history.replaceState(history.state, "", `${location.pathname}${query}`);
}

function Lamps({ meters, t }: { meters: Meters | undefined; t: Translate }) {
  const entries = Object.entries(meters?.sloPasses ?? {});
  if (!entries.length) return <span className="duel-quiet">{t("duel.match.noTest")}</span>;
  return (
    <span className="duel-lamps">
      {entries.map(([metric, pass]) => (
        <span
          key={metric}
          className={pass ? "duel-lamp duel-lamp-ok" : "duel-lamp duel-lamp-fail"}
          data-pass={pass}
        >
          <Icon name={pass ? "pass" : "fail"} />
          <span>{metricName(metric)}</span>
          <span className="sr-only">{t(pass ? "duel.match.pass" : "duel.match.fail")}</span>
        </span>
      ))}
    </span>
  );
}

function StatusBar({
  duel,
  me,
  meters,
  offset,
  t,
}: {
  duel: Duel;
  me: string;
  meters: Record<string, Meters>;
  offset: number;
  t: Translate;
}) {
  const now = useNow(true);
  const { mine, other } = sides(duel, me);
  const left = secondsLeft(duel.endsAt, offset, now);
  const ending = left !== null && left > 0 && left <= 10 ? left : 0;
  useEffect(() => {
    if (ending) feedback("tick");
  }, [ending]);
  const late = left !== null && left <= 30;
  // The time bar: the share of the build time that is left. Duels last 4 minutes.
  const start = duel.startedAt ? Date.parse(duel.startedAt) : Number.NaN;
  const end = duel.endsAt ? Date.parse(duel.endsAt) : Number.NaN;
  const total = Number.isFinite(start) && end > start ? (end - start) / 1000 : 240;
  const share = left === null ? 1 : Math.max(0, Math.min(1, left / total));
  const side = (player: typeof mine, own: boolean) => (
    <div className={own ? "duel-status-side" : "duel-status-side duel-status-other"}>
      <p className="duel-status-name">
        {player && <TraceAvatar id={player.userId} />}
        <span>{own ? t("duel.you") : (player?.handle ?? t("duel.match.opponent"))}</span>
      </p>
      <Lamps meters={player ? meters[player.userId] : undefined} t={t} />
      <p className="duel-quiet tabular duel-status-parts">
        {t("duel.match.parts", { count: player ? (meters[player.userId]?.partCount ?? 0) : 0 })}
      </p>
    </div>
  );
  return (
    <section className="duel-status" aria-label={t("duel.match.status")}>
      {side(mine, true)}
      <div className={late ? "duel-timer duel-timer-late" : "duel-timer"}>
        <p className="duel-timer-text">
          <svg className="duel-clock" viewBox="0 0 24 24" aria-hidden="true">
            <circle cx="12" cy="13" r="7.5" />
            <path d="M12 9V13L14.5 15.5M10 3H14" />
          </svg>
          <span className="sr-only">{t("duel.match.timeLeft")}</span>
          <span className="tabular" aria-live="off">
            {left === null ? "-:--" : clockText(left)}
          </span>
        </p>
        <span className="duel-timer-bar" aria-hidden="true">
          <span style={{ transform: `scaleX(${share})` }} />
        </span>
      </div>
      {side(other, false)}
    </section>
  );
}

const outcomeTone: Record<Outcome, string> = {
  won: "pass",
  lost: "fail",
  draw: "even",
  cancelled: "even",
  pending: "open",
};

/** The rating as a large number that counts to its value. Screen readers get one line. */
function RatingStat({
  rating,
  t,
  locale,
}: {
  rating: number | null;
  t: Translate;
  locale: Locale;
}) {
  const shown = useCountUp(rating ?? 0, 600);
  return (
    <div className="duel-stat">
      <p className="duel-eyebrow" aria-hidden="true">
        {t("duel.result.ratingLabel")}
      </p>
      {rating === null ? (
        <p className="duel-rating duel-rating-none">{t("duel.lobby.noRating")}</p>
      ) : (
        <p className="duel-rating">
          <span className="sr-only">
            {t("duel.lobby.rating", { rating: formatNumber(rating, locale) })}
          </span>
          <span className="duel-rating-value" aria-hidden="true">
            {formatNumber(shown, locale)}
          </span>
        </p>
      )}
    </div>
  );
}

function Lobby({
  me,
  online,
  matchmaking,
  notice,
  find,
  open,
  t,
  locale,
}: {
  me: string;
  online: boolean;
  matchmaking: boolean;
  notice?: MessageKey;
  find: () => void;
  open: (id: string) => void;
  t: Translate;
  locale: Locale;
}) {
  const [history, setHistory] = useState<Duel[] | null | "error">(null);
  useEffect(() => {
    if (!online) return;
    const abort = new AbortController();
    api
      .GET("/v1/me/duels", { signal: abort.signal })
      .then((response) => {
        if (!abort.signal.aborted) setHistory(response.data?.items ?? "error");
      })
      .catch(() => {
        if (!abort.signal.aborted) setHistory("error");
      });
    return () => abort.abort();
  }, [online]);
  const items = Array.isArray(history) ? history : [];
  const rating = currentRating(items, me);
  const active = openDuel(items);
  const record = { won: 0, lost: 0, draw: 0 };
  for (const duel of items) {
    const outcome = outcomeOf(duel, me);
    if (outcome === "won" || outcome === "lost" || outcome === "draw") record[outcome] += 1;
  }
  return (
    <section className="duel-lobby" aria-labelledby="duel-lobby-title">
      <h2 id="duel-lobby-title" className="sr-only">
        {t("duel.lobby.title")}
      </h2>
      <div className="duel-card duel-home">
        <div className="duel-home-stats">
          <RatingStat rating={history === null ? null : rating} t={t} locale={locale} />
          {items.length > 0 && (
            <dl className="duel-record">
              {(["won", "lost", "draw"] as const).map((key) => (
                <div key={key} data-tone={outcomeTone[key]}>
                  <dt>
                    <OutcomeGlyph outcome={key} />
                    {t(outcomeKeys[key])}
                  </dt>
                  <dd className="tabular">{formatNumber(record[key], locale)}</dd>
                </div>
              ))}
            </dl>
          )}
        </div>
        <div className="duel-find">
          <button
            type="button"
            className="btn btn-primary btn-lg"
            disabled={!online || !matchmaking}
            onClick={find}
          >
            <Icon name="run" />
            {t(active ? "duel.lobby.return" : "duel.lobby.find")}
          </button>
          <p className="duel-quiet">
            {!online
              ? t("duel.notice.offline")
              : !matchmaking
                ? t("duel.notice.matchmakingOff")
                : active
                  ? t("duel.lobby.open")
                  : t("duel.lobby.rules")}
            {online && !matchmaking && (
              <>
                {" "}
                <a href="/settings#privacy">{t("duel.lobby.settings")}</a>
              </>
            )}
          </p>
          {notice && (
            <p className="duel-quiet duel-notice" role="status">
              {t(notice)}
            </p>
          )}
        </div>
      </div>
      <section className="duel-history" aria-labelledby="duel-history-title">
        <h2 id="duel-history-title">{t("duel.history.title")}</h2>
        {history === null ? (
          <ol className="duel-history-list duel-history-skeleton" aria-hidden="true">
            {[0, 1, 2].map((row) => (
              <li key={row}>
                <span />
              </li>
            ))}
          </ol>
        ) : history === "error" ? (
          <p className="duel-quiet duel-empty">{t("duel.history.failed")}</p>
        ) : items.length === 0 ? (
          <p className="duel-quiet duel-empty">{t("duel.history.empty")}</p>
        ) : (
          <ol className="duel-history-list">
            {items.slice(0, 20).map((duel, index) => {
              const { mine, other } = sides(duel, me);
              const change = duel.status === "finished" ? ratingChange(mine) : null;
              const date = new Date(duel.startedAt ?? "");
              const outcome = outcomeOf(duel, me);
              return (
                <li key={duel.id} style={{ "--i": index } as React.CSSProperties}>
                  <a
                    href={`/duel?id=${encodeURIComponent(duel.id)}`}
                    onClick={(event) => {
                      event.preventDefault();
                      open(duel.id);
                    }}
                  >
                    <span className="duel-history-player">
                      {other && <TraceAvatar id={other.userId} />}
                      <span>{other?.handle ?? t("duel.match.opponent")}</span>
                    </span>
                    <span className="duel-outcome-chip" data-tone={outcomeTone[outcome]}>
                      <OutcomeGlyph outcome={outcome} />
                      {t(outcomeKeys[outcome])}
                    </span>
                    <span
                      className="tabular duel-history-num duel-history-delta"
                      data-sign={change ? Math.sign(change.delta) : undefined}
                    >
                      {change ? signed(change.delta) : ""}
                    </span>
                    <span className="tabular duel-history-num duel-quiet">
                      {Number.isNaN(date.getTime())
                        ? ""
                        : new Intl.DateTimeFormat(locale, {
                            month: "short",
                            day: "numeric",
                          }).format(date)}
                    </span>
                  </a>
                </li>
              );
            })}
          </ol>
        )}
      </section>
    </section>
  );
}

/** The queue: rings that reach as far as the rating window. */
function Radar({ window: reach }: { window: number | null }) {
  const visible = usePageVisible();
  const scale =
    reach === null ? 0.35 : Math.min(1, 0.3 + (Math.log2(Math.max(100, reach) / 100) + 1) * 0.23);
  return (
    <div
      className="duel-radar"
      data-paused={visible ? undefined : "true"}
      style={{ "--reach": scale } as React.CSSProperties}
      aria-hidden="true"
    >
      <span className="duel-radar-reach" />
      <span className="duel-radar-ring" />
      <span className="duel-radar-ring" />
      <span className="duel-radar-ring" />
      <span className="duel-radar-you" />
    </div>
  );
}

export default function DuelApp() {
  const { t, locale } = useMessages();
  const player = usePlayer();
  const online = useOnline();
  const [ready, setReady] = useState(false);
  const [signIn, setSignIn] = useState(0);
  const signInButton = useRef<HTMLButtonElement>(null);
  const [stage, setStage] = useState<Stage>(() => {
    const id = new URLSearchParams(location.search).get("id");
    return id ? { kind: "result", id, duel: null } : { kind: "lobby" };
  });
  const [meters, setMeters] = useState<Record<string, Meters>>({});
  const [offset, setOffset] = useState(0);
  const [pack, setPack] = useState<CorePack | null>(null);
  const [text, setText] = useState<Record<string, LevelText>>({});
  const [submitted, setSubmitted] = useState(false);
  const connection = useRef<DuelConnection | null>(null);
  const offsetRef = useRef(0);
  const now = useNow(stage.kind === "queued");
  useEffect(() => {
    void loadPlayer().finally(() => setReady(true));
  }, []);
  useEffect(() => () => connection.current?.close(), []);
  useEffect(() => {
    if (stage.kind !== "match" || pack) return;
    void loadCore()
      .then(setPack)
      .catch(() => {});
    void loadText(locale)
      .then((value) => setText(value.levels))
      .catch(() => {});
  }, [stage.kind, pack, locale]);
  const handle = useCallback((event: DuelEvent) => {
    switch (event.type) {
      case "state": {
        const value = event.data;
        offsetRef.current = clockOffset(value.serverTime);
        setOffset(offsetRef.current);
        const duel = value.duel;
        if (duel?.status === "building") setStage({ kind: "match", duel });
        else if (duel?.status === "judging") setStage({ kind: "judging", duel });
        else if (duel?.status === "finished") {
          setQuery(duel.id);
          setStage({ kind: "result", id: duel.id, duel });
        } else if (value.queuedAt)
          setStage({
            kind: "queued",
            window: value.ratingWindow ?? null,
            since: Date.parse(value.queuedAt) - offsetRef.current,
            ghost: value.ghostOffer ?? null,
          });
        break;
      }
      case "queued":
        setStage((old) => ({
          kind: "queued",
          window: event.data.rating_window,
          since: Date.parse(event.data.queued_at) - offsetRef.current,
          ghost: old.kind === "queued" ? old.ghost : null,
        }));
        break;
      case "ghost_offered":
        setStage((old) =>
          old.kind === "queued"
            ? { ...old, ghost: { id: event.data.ghost_id, rating: event.data.rating } }
            : old,
        );
        break;
      case "matched":
        // The player can wait in another tab.
        feedback("match", { background: true });
        setSubmitted(false);
        setMeters({});
        setStage({ kind: "match", duel: event.data });
        break;
      case "started":
        feedback("go", { background: true });
        setStage((old) =>
          old.kind === "match" && old.duel.id === event.data.duel_id
            ? {
                kind: "match",
                duel: { ...old.duel, endsAt: event.data.ends_at, phase: "building" },
              }
            : old,
        );
        break;
      case "meters":
        setMeters((old) => ({ ...old, [event.data.playerId]: event.data }));
        break;
      case "judging":
        setStage((old) => ({ kind: "judging", duel: old.kind === "match" ? old.duel : null }));
        break;
      case "finished":
        feedback(resultSound[outcomeOf(event.data, getPlayer()?.id ?? "")]);
        setQuery(event.data.id);
        setStage({ kind: "result", id: event.data.id, duel: event.data });
        break;
      case "cancelled":
        setStage({ kind: "lobby", notice: "duel.notice.cancelled" });
        break;
      case "error":
        setStage({ kind: "lobby", notice: "duel.notice.failed" });
        break;
    }
  }, []);
  const find = () => {
    connection.current?.close();
    setQuery(null);
    const link = createDuelConnection({
      ticket: async () => {
        const response = await api.POST("/v1/duels/queue", {
          ...mutation,
          body: { mode: "live" },
          signal: AbortSignal.timeout(15_000),
        });
        if (response.data) return response.data;
        const status = response.response.status;
        if (status !== 429 && (status < 500 || status === 501)) {
          // Stop the retry loop: this answer will not change.
          queueMicrotask(() => {
            link.close();
            setStage({ kind: "lobby", notice: refusal(status) });
          });
        }
        throw new Error(String(status));
      },
      onEvent: handle,
    });
    connection.current = link;
    setStage({ kind: "queued", window: null, since: Date.now(), ghost: null });
    link.connect();
  };
  const cancel = async () => {
    connection.current?.close();
    connection.current = null;
    setStage({ kind: "lobby" });
    await api.DELETE("/v1/duels/queue", mutation).catch(() => {});
  };
  const send = (runId: string) => {
    try {
      connection.current?.send({ type: "submit", data: { run_id: runId } });
      setSubmitted(true);
    } catch {
      setSubmitted(false);
    }
  };
  if (!ready) return null;
  if (!player)
    return (
      <section className="duel-guest duel-card">
        <AccountControl
          external={{ request: signIn, returnFocus: () => signInButton.current?.focus() }}
          recovery={false}
          managePlayer={false}
        />
        <span className="duel-guest-mark" aria-hidden="true">
          <Icon name="lock" />
        </span>
        <p className="duel-guest-line">{t("duel.guest")}</p>
        <p className="duel-quiet">{t("duel.lobby.rules")}</p>
        <button
          ref={signInButton}
          type="button"
          className="btn btn-primary"
          onClick={() => setSignIn((value) => value + 1)}
        >
          {t("duel.signIn")}
        </button>
      </section>
    );
  const me = player.id;
  switch (stage.kind) {
    case "lobby":
      return (
        <Lobby
          me={me}
          online={online}
          matchmaking={player.prefs.duelMatchmaking !== false}
          notice={stage.notice}
          find={find}
          open={(id) => {
            setQuery(id);
            setStage({ kind: "result", id, duel: null });
          }}
          t={t}
          locale={locale}
        />
      );
    case "queued":
      return (
        <section className="duel-queue duel-card" aria-live="polite">
          <Radar window={stage.window} />
          <p className="duel-queue-line">
            {stage.window === null
              ? t("duel.queue.joining")
              : t("duel.queue.window", { window: formatNumber(stage.window, locale) })}
          </p>
          <p className="duel-quiet tabular">
            {t("duel.queue.waiting", {
              time: clockText(Math.max(0, Math.floor((now - stage.since) / 1000))),
            })}
          </p>
          {stage.ghost && (
            <div className="duel-ghost">
              <span className="duel-ghost-mark" aria-hidden="true">
                <GhostGlyph />
              </span>
              <p>
                {t("duel.queue.ghost", {
                  rating: formatNumber(Math.round(stage.ghost.rating), locale),
                })}
              </p>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => {
                  const ghost = stage.ghost;
                  if (!ghost) return;
                  try {
                    connection.current?.send({
                      type: "accept_ghost",
                      data: { ghost_id: ghost.id },
                    });
                  } catch {
                    setStage({ kind: "lobby", notice: "duel.notice.failed" });
                  }
                }}
              >
                {t("duel.queue.raceGhost")}
              </button>
            </div>
          )}
          <button type="button" className="btn btn-text" onClick={() => void cancel()}>
            {t("duel.queue.cancel")}
          </button>
        </section>
      );
    case "match":
      return (
        <section className="duel-match">
          <StatusBar duel={stage.duel} me={me} meters={meters} offset={offset} t={t} />
          {submitted && (
            <p className="duel-quiet" role="status">
              {t("duel.match.submitted")}
            </p>
          )}
          {pack ? (
            <DuelBoard
              duel={stage.duel}
              pack={pack}
              text={text[stage.duel.levelRef]}
              locked={stage.duel.phase !== "building"}
              submit={send}
              t={t}
              locale={locale}
            />
          ) : (
            <p className="duel-quiet" role="status">
              {t("duel.board.opening")}
            </p>
          )}
        </section>
      );
    case "judging":
      return (
        <section className="duel-judging">
          {stage.duel && (
            <StatusBar duel={stage.duel} me={me} meters={meters} offset={offset} t={t} />
          )}
          <p role="status">{t("duel.judging")}</p>
        </section>
      );
    case "result":
      return (
        <DuelResult
          id={stage.id}
          initial={stage.duel}
          me={me}
          t={t}
          locale={locale}
          back={() => {
            setQuery(null);
            setStage({ kind: "lobby" });
          }}
        />
      );
  }
}
