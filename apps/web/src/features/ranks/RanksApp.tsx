import { formatNumber, type MessageKey } from "@cogore/i18n";
import { type KeyboardEvent, useCallback, useEffect, useId, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { type ApiTypes, api, apiOrigin } from "../../lib/api";
import { dailyDay, dailyNumber, FIRST_DAILY } from "../../lib/daily-number";
import { type Translate, useMessages } from "../../lib/i18n";
import { metricValue } from "../../lib/metrics";
import { localDB } from "../../state/local";
import { usePlayer } from "../../state/player";
import { AccountControl } from "../auth/AccountControl";
import { useCountUp } from "../map/useCountUp";
import { TraceAvatar } from "./avatar";
import {
  type Bar,
  barOf,
  histogramBars,
  type Metric,
  metrics,
  parseView,
  periods,
  type RankRow,
  type RanksView,
  type RunColumn,
  rankRows,
  runColumnKeys,
  runText,
  scopeOf,
  shownRunColumns,
  type Tab,
  tabs,
  topPercent,
  viewQuery,
  wholeScore,
} from "./data";
import "./ranks.css";

export interface LevelOption {
  id: string;
  title: string;
  world: string;
}
export interface WorldOption {
  id: string;
  name: string;
}

type Board = ApiTypes["Leaderboard"];
type Load<T> =
  | { state: "loading" }
  | { state: "offline" }
  | { state: "missing" }
  | { state: "error" }
  | { state: "ready"; value: T };

const tabKeys: Record<Tab, MessageKey> = {
  daily: "ranks.tab.daily",
  levels: "ranks.tab.levels",
  duels: "ranks.tab.duels",
};
const metricKeys: Record<Metric, MessageKey> = {
  cost: "report.metric.cost",
  p99: "report.metric.p99",
  parts: "report.metric.parts",
};
const periodKeys: Record<(typeof periods)[number], MessageKey> = {
  all: "ranks.period.all",
  month: "ranks.period.month",
  week: "ranks.period.week",
  day: "ranks.period.day",
};

/** True after `ms` of `on`, so a fast answer shows no loading line. */
function useLate(on: boolean, ms = 300) {
  const [late, setLate] = useState(false);
  useEffect(() => {
    setLate(false);
    if (!on) return;
    const timer = setTimeout(() => setLate(true), ms);
    return () => clearTimeout(timer);
  }, [on, ms]);
  return late;
}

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

/**
 * The public board. A stale session cookie makes the API answer 401 for a public read,
 * so that case asks once more with no cookie.
 */
async function readBoard(
  scope: string,
  query: { period?: string; friends?: number; cursor?: string },
  signal: AbortSignal,
): Promise<{ status: number; data?: Board }> {
  const response = await api.GET("/v1/leaderboards/{scope}", {
    params: { path: { scope }, query },
    signal,
  });
  if (response.response.status !== 401 || query.friends) {
    return { status: response.response.status, data: response.data };
  }
  const url = new URL(`/v1/leaderboards/${encodeURIComponent(scope)}`, apiOrigin);
  for (const [key, value] of Object.entries(query))
    if (value !== undefined) url.searchParams.set(key, String(value));
  const plain = await fetch(url, { credentials: "omit", signal });
  return { status: plain.status, data: plain.ok ? ((await plain.json()) as Board) : undefined };
}

function useBoard(view: RanksView, online: boolean, attempt: number, account: string) {
  const scope = scopeOf(view);
  const period = view.tab === "levels" && view.period !== "all" ? view.period : undefined;
  const friends = view.friends ? 1 : undefined;
  const [load, setLoad] = useState<Load<Board>>({ state: "loading" });
  const [busy, setBusy] = useState(false);
  const controller = useRef<AbortController | null>(null);
  useEffect(() => {
    // A new account (sign-in or sign-out) changes the pinned row, so read again.
    void attempt;
    void account;
    if (!online) {
      setLoad({ state: "offline" });
      return;
    }
    const abort = new AbortController();
    controller.current = abort;
    setLoad({ state: "loading" });
    readBoard(scope, { period, friends }, abort.signal)
      .then(({ status, data }) => {
        if (abort.signal.aborted) return;
        if (data) setLoad({ state: "ready", value: data });
        else setLoad({ state: status === 404 ? "missing" : "error" });
      })
      .catch(() => {
        if (!abort.signal.aborted) setLoad({ state: navigator.onLine ? "error" : "offline" });
      });
    return () => abort.abort();
  }, [scope, period, friends, online, attempt, account]);
  const more = useCallback(async () => {
    if (load.state !== "ready" || !load.value.nextCursor || busy) return;
    const signal = controller.current?.signal ?? new AbortController().signal;
    setBusy(true);
    try {
      const { data } = await readBoard(
        scope,
        { period, friends, cursor: load.value.nextCursor },
        signal,
      );
      if (!data || signal.aborted) return;
      setLoad((old) => {
        if (old.state !== "ready") return old;
        const seen = new Set(old.value.items.map((item) => item.userId));
        return {
          state: "ready",
          value: {
            ...data,
            items: [...old.value.items, ...data.items.filter((item) => !seen.has(item.userId))],
            me: data.me ?? old.value.me,
          },
        };
      });
    } catch {
      // The rows on screen stay. The button stays for another try.
    } finally {
      setBusy(false);
    }
  }, [load, busy, scope, period, friends]);
  return { load, more, busy };
}

type Best = Partial<Record<Metric, number>>;

/** This device's best passed run on a level, for the "You" bin. */
function useLocalBest(level: string, enabled: boolean): Best {
  const [best, setBest] = useState<Best>({});
  useEffect(() => {
    setBest({});
    if (!enabled) return;
    let current = true;
    void localDB()
      .then((db) => db.get("progress", level))
      .then((entry) => {
        if (!current || !entry?.bestReport?.pass) return;
        setBest({ cost: entry.bestCost, p99: entry.bestP99, parts: entry.bestParts });
      })
      .catch(() => {});
    return () => {
      current = false;
    };
  }, [level, enabled]);
  return best;
}

function useHistograms(level: string, enabled: boolean, online: boolean) {
  const [load, setLoad] = useState<Load<ApiTypes["Histograms"]>>({ state: "loading" });
  useEffect(() => {
    if (!enabled) return;
    if (!online) {
      setLoad({ state: "offline" });
      return;
    }
    const abort = new AbortController();
    setLoad({ state: "loading" });
    api
      .GET("/v1/levels/{id}/histograms", { params: { path: { id: level } }, signal: abort.signal })
      .then((response) => {
        if (abort.signal.aborted) return;
        setLoad(response.data ? { state: "ready", value: response.data } : { state: "error" });
      })
      .catch(() => {
        if (!abort.signal.aborted) setLoad({ state: "error" });
      });
    return () => abort.abort();
  }, [level, enabled, online]);
  return load;
}

function binText(metric: Metric, bar: Bar, t: Translate) {
  if (bar.upper === 0) return metricValue(metric, 0);
  if (metric === "parts") return edgeText(metric, bar.lower, t);
  return t("ranks.histogram.range", {
    from: metricValue(metric, bar.lower),
    to: metricValue(metric, bar.upper),
  });
}

/** The value at one end of the axis. */
function edgeText(metric: Metric, value: number, t: Translate) {
  return metric === "parts" ? t("ranks.histogram.parts", { n: value }) : metricValue(metric, value);
}

function Histogram({
  metric,
  buckets,
  you,
  t,
  locale,
}: {
  metric: Metric;
  buckets: readonly ApiTypes["HistogramBucket"][];
  you: number | undefined;
  t: Translate;
  locale: ReturnType<typeof useMessages>["locale"];
}) {
  const bars = histogramBars(metric, buckets);
  const yours = barOf(bars, you);
  const top = Math.max(1, ...bars.map((bar) => bar.count));
  const total = bars.reduce((sum, bar) => sum + bar.count, 0);
  const name = t(metricKeys[metric]);
  const first = bars[0],
    last = bars.at(-1);
  const summary = [
    t("ranks.histogram.summary", { metric: name, players: formatNumber(total, locale) }),
    yours >= 0 && bars[yours]
      ? t("ranks.histogram.yours", { range: binText(metric, bars[yours], t) })
      : "",
  ]
    .filter(Boolean)
    .join(" ");
  return (
    <figure className="ranks-histogram">
      <figcaption>{name}</figcaption>
      {bars.length === 0 ? (
        <p className="ranks-quiet">{t("ranks.histogram.empty")}</p>
      ) : (
        <>
          <div className="ranks-histogram-plot" role="img" aria-label={summary}>
            {bars.map((bar, index) => (
              <span
                key={`${bar.lower}-${bar.upper}`}
                className={index === yours ? "ranks-bar ranks-bar-you" : "ranks-bar"}
                style={
                  {
                    blockSize: bar.count ? `max(2px, ${(bar.count / top) * 100}%)` : "0",
                    "--i": index,
                  } as React.CSSProperties
                }
              >
                {index === yours && (
                  <span className="ranks-bar-label" aria-hidden="true">
                    {t("ranks.you")}
                  </span>
                )}
              </span>
            ))}
          </div>
          <p className="ranks-histogram-axis" aria-hidden="true">
            <span>{first ? edgeText(metric, first.upper === 0 ? 0 : first.lower, t) : ""}</span>
            <span>
              {last && last !== first
                ? edgeText(metric, metric === "parts" ? last.lower : last.upper, t)
                : ""}
            </span>
          </p>
        </>
      )}
    </figure>
  );
}

function Histograms({
  level,
  online,
  best,
  t,
  locale,
}: {
  level: string;
  online: boolean;
  best: Best;
  t: Translate;
  locale: ReturnType<typeof useMessages>["locale"];
}) {
  const load = useHistograms(level, true, online);
  const late = useLate(load.state === "loading");
  if (load.state === "loading")
    return late ? (
      <p className="ranks-quiet" role="status">
        {t("ranks.histogram.loading")}
      </p>
    ) : null;
  if (load.state !== "ready")
    return (
      <p className="ranks-quiet" role="status">
        {t(load.state === "offline" ? "ranks.offline" : "ranks.histogram.failed")}
      </p>
    );
  return (
    <section className="ranks-histograms" aria-label={t("ranks.histogram.label")}>
      {metrics.map((metric) => (
        <Histogram
          key={metric}
          metric={metric}
          buckets={load.value[metric]}
          you={best[metric]}
          t={t}
          locale={locale}
        />
      ))}
    </section>
  );
}

function Row({
  row,
  view,
  columns,
  t,
  locale,
  pinned = false,
  index = 0,
}: {
  row: RankRow;
  view: RanksView;
  columns: readonly RunColumn[];
  t: Translate;
  locale: ReturnType<typeof useMessages>["locale"];
  pinned?: boolean;
  /** Place in the list, for the entrance stagger. */
  index?: number;
}) {
  const { entry } = row;
  const score =
    view.tab === "levels"
      ? metricValue(view.metric, entry.score)
      : formatNumber(wholeScore(entry.score), locale);
  const when = new Date(entry.submittedAt);
  const date = Number.isNaN(when.getTime())
    ? ""
    : view.tab === "daily"
      ? new Intl.DateTimeFormat(locale, {
          hour: "2-digit",
          minute: "2-digit",
          hourCycle: "h23",
          timeZone: "UTC",
        }).format(when)
      : new Intl.DateTimeFormat(locale, { month: "short", day: "numeric" }).format(when);
  return (
    <tr
      className={row.mine ? "ranks-row ranks-row-mine" : "ranks-row"}
      style={{ "--i": Math.min(index, 12) } as React.CSSProperties}
    >
      <td className="ranks-rank">
        <span
          className="ranks-rank-pad"
          data-top={entry.rank === 1 ? "first" : entry.rank <= 3 ? "podium" : undefined}
        >
          {row.shared && <span aria-hidden="true">=</span>}
          {formatNumber(entry.rank, locale)}
        </span>
        {row.shared && <span className="sr-only">{t("ranks.shared")}</span>}
      </td>
      <th scope="row" className="ranks-player">
        <span className="ranks-player-inner">
          <TraceAvatar id={entry.userId} />
          <span className="ranks-handle">{entry.handle}</span>
          {row.mine && (
            <span className="ranks-you">{t(pinned ? "ranks.youPinned" : "ranks.you")}</span>
          )}
        </span>
      </th>
      <td className="ranks-num">{score}</td>
      {columns.map((column) => (
        <td key={column} className="ranks-num">
          {runText(entry, column, locale)}
        </td>
      ))}
      <td className="ranks-num ranks-when">{date}</td>
    </tr>
  );
}

function Table({
  board,
  view,
  caption,
  userId,
  more,
  busy,
  t,
  locale,
}: {
  board: Board;
  view: RanksView;
  caption: string;
  userId: string | null;
  more: () => void;
  busy: boolean;
  t: Translate;
  locale: ReturnType<typeof useMessages>["locale"];
}) {
  const captionId = useId();
  const { rows, pinned } = rankRows(board.items, board.me, userId);
  // RET-09: the run behind each rank. A level board already shows its own metric.
  const columns = shownRunColumns(
    board.me ? [...board.items, board.me] : board.items,
    view.tab === "levels" ? view.metric : undefined,
  );
  if (rows.length === 0 && !pinned)
    return (
      <p className="ranks-quiet" role="status">
        {t(
          view.friends
            ? "ranks.emptyFriends"
            : view.tab === "daily" && view.day < (dailyNumber() ?? view.day)
              ? "ranks.emptyDay"
              : "ranks.empty",
        )}
      </p>
    );
  const scoreHead =
    view.tab === "levels"
      ? t(metricKeys[view.metric])
      : view.tab === "duels"
        ? t("ranks.column.rating")
        : t("ranks.column.score");
  return (
    <>
      {/* biome-ignore lint/a11y/noNoninteractiveTabindex: Keyboard users must scroll the rank table on phones. */}
      <section className="ranks-table-wrap" aria-labelledby={captionId} tabIndex={0}>
        <table className="ranks-table">
          <caption id={captionId} className={view.tab === "daily" ? "sr-only" : undefined}>
            {caption}
          </caption>
          <thead>
            <tr>
              <th scope="col" className="ranks-rank">
                {t("ranks.column.rank")}
              </th>
              <th scope="col">{t("ranks.column.player")}</th>
              <th scope="col" className="ranks-num">
                {scoreHead}
              </th>
              {columns.map((column) => (
                <th key={column} scope="col" className="ranks-num">
                  {t(runColumnKeys[column])}
                </th>
              ))}
              <th scope="col" className="ranks-num ranks-when">
                {t(view.tab === "daily" ? "ranks.column.time" : "ranks.column.date")}
              </th>
            </tr>
          </thead>
          {pinned && (
            <tbody className="ranks-pinned">
              <Row row={pinned} view={view} columns={columns} t={t} locale={locale} pinned />
            </tbody>
          )}
          <tbody>
            {rows.map((row, index) => (
              <Row
                key={row.entry.userId}
                index={index}
                row={row}
                view={view}
                columns={columns}
                t={t}
                locale={locale}
              />
            ))}
          </tbody>
        </table>
      </section>
      {board.nextCursor && (
        <button type="button" className="btn btn-text ranks-more" disabled={busy} onClick={more}>
          {t(busy ? "ranks.loadingMore" : "ranks.more")}
        </button>
      )}
    </>
  );
}

/** RET-09: the player's place on a Daily board, as one card. The rank counts up. */
function Standing({
  userId,
  handle,
  rank,
  total,
  top,
  t,
  locale,
}: {
  userId: string;
  handle: string;
  rank: number;
  total: number;
  top: number;
  t: Translate;
  locale: ReturnType<typeof useMessages>["locale"];
}) {
  const shown = useCountUp(rank);
  return (
    <div className="ranks-standing">
      <TraceAvatar id={userId} className="ranks-standing-avatar" />
      <p className="ranks-mine" data-rank-of>
        <span className="ranks-standing-handle">{handle}</span>{" "}
        <span className="ranks-standing-line">
          {t("progress.rankOf", {
            rank: formatNumber(shown, locale),
            total: formatNumber(total, locale),
            percent: formatNumber(top, locale),
          })}
        </span>
      </p>
    </div>
  );
}

export default function RanksApp({
  levels,
  worlds,
}: {
  levels: readonly LevelOption[];
  worlds: readonly WorldOption[];
}) {
  const { t, locale } = useMessages();
  const player = usePlayer();
  const online = useOnline();
  const today = dailyNumber() ?? 1;
  const firstLevel = levels[0]?.id ?? "";
  const defaults = useRef({
    day: today,
    level: firstLevel,
    levels: new Set(levels.map((level) => level.id)),
  }).current;
  const [view, setView] = useState<RanksView>(() => parseView(location.search, defaults));
  const [attempt, setAttempt] = useState(0);
  const [signIn, setSignIn] = useState(0);
  const signInButton = useRef<HTMLButtonElement>(null);
  const tabRefs = useRef<Partial<Record<Tab, HTMLButtonElement | null>>>({});
  const base = useId();
  // A signed-out view cannot ask for friends.
  const friends = view.friends && Boolean(player);
  const shown = friends === view.friends ? view : { ...view, friends };
  const { load, more, busy } = useBoard(shown, online, attempt, player?.id ?? "");
  const late = useLate(load.state === "loading");
  const best = useLocalBest(view.level, view.tab === "levels");
  useEffect(() => {
    const query = viewQuery(shown, defaults);
    if (query !== location.search)
      history.replaceState(history.state, "", `${location.pathname}${query}${location.hash}`);
  }, [shown, defaults]);
  useEffect(() => {
    tabRefs.current[view.tab]?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [view.tab]);
  const update = (patch: Partial<RanksView>) => setView((old) => ({ ...old, ...patch }));
  const onTabKey = (event: KeyboardEvent<HTMLButtonElement>) => {
    const index = tabs.indexOf(view.tab);
    const next =
      event.key === "ArrowRight"
        ? tabs[(index + 1) % tabs.length]
        : event.key === "ArrowLeft"
          ? tabs[(index + tabs.length - 1) % tabs.length]
          : event.key === "Home"
            ? tabs[0]
            : event.key === "End"
              ? tabs[tabs.length - 1]
              : undefined;
    if (!next) return;
    event.preventDefault();
    update({ tab: next });
    tabRefs.current[next]?.focus();
  };
  const level = levels.find((item) => item.id === view.level);
  const caption =
    view.tab === "daily"
      ? t("ranks.caption.daily", { date: dailyDay(view.day, locale) })
      : view.tab === "levels"
        ? t("ranks.caption.level", {
            level: level?.title ?? view.level,
            metric: t(metricKeys[view.metric]),
            period: t(periodKeys[view.period]),
          })
        : t("ranks.caption.duels");
  const board = load.state === "ready" ? load.value : null;
  // An empty table says one thing: be the first.
  const empty = board !== null && !board.items.length && !board.me;
  const levelBest: Best =
    board?.me && view.tab === "levels" ? { ...best, [view.metric]: board.me.score } : best;
  // RET-09: "Rank 41 of 1,203 · top 4%" on a Daily board, out of all ranked players.
  const myTop =
    board?.me && view.tab === "daily" && !shown.friends
      ? topPercent(board.me.rank, board.total)
      : null;
  return (
    <div className="ranks">
      <AccountControl
        external={{ request: signIn, returnFocus: () => signInButton.current?.focus() }}
        recovery={false}
      />
      <div className="ranks-tabs" role="tablist" aria-label={t("ranks.tabs")}>
        {tabs.map((tab) => (
          <button
            key={tab}
            ref={(node) => {
              tabRefs.current[tab] = node;
            }}
            type="button"
            role="tab"
            id={`${base}-${tab}`}
            className="ranks-tab"
            aria-selected={view.tab === tab}
            aria-controls={`${base}-panel`}
            tabIndex={view.tab === tab ? 0 : -1}
            onClick={() => update({ tab })}
            onKeyDown={onTabKey}
          >
            {t(tabKeys[tab])}
          </button>
        ))}
      </div>
      <div
        className="ranks-panel"
        role="tabpanel"
        id={`${base}-panel`}
        aria-labelledby={`${base}-${view.tab}`}
      >
        <div className="ranks-controls">
          {view.tab === "daily" && (
            <div className="ranks-day">
              <button
                type="button"
                className="btn btn-secondary"
                disabled={view.day <= FIRST_DAILY}
                onClick={() => update({ day: Math.max(FIRST_DAILY, view.day - 1) })}
              >
                <Icon name="back" />
                <span className="ranks-day-word">{t("ranks.day.earlier")}</span>
              </button>
              <span className="ranks-day-label tabular">
                {t("ranks.caption.daily", { date: dailyDay(view.day, locale) })}
              </span>
              <button
                type="button"
                className="btn btn-secondary"
                disabled={view.day >= today}
                onClick={() => update({ day: Math.min(today, view.day + 1) })}
              >
                <span className="ranks-day-word">{t("ranks.day.later")}</span>
                <Icon name="forward" />
              </button>
            </div>
          )}
          {view.tab === "levels" && (
            <>
              <label className="ranks-field ranks-field-level">
                <span>{t("ranks.field.level")}</span>
                <span className="ranks-select">
                  <select
                    value={view.level}
                    onChange={(event) => update({ level: event.target.value })}
                  >
                    {worlds.map((world) => {
                      const options = levels.filter((item) => item.world === world.id);
                      return options.length ? (
                        <optgroup key={world.id} label={world.name}>
                          {options.map((item) => (
                            <option key={item.id} value={item.id}>
                              {item.title}
                            </option>
                          ))}
                        </optgroup>
                      ) : null;
                    })}
                  </select>
                </span>
              </label>
              <label className="ranks-field">
                <span>{t("ranks.field.metric")}</span>
                <span className="ranks-select">
                  <select
                    value={view.metric}
                    onChange={(event) => update({ metric: event.target.value as Metric })}
                  >
                    {metrics.map((metric) => (
                      <option key={metric} value={metric}>
                        {t(metricKeys[metric])}
                      </option>
                    ))}
                  </select>
                </span>
              </label>
              <label className="ranks-field">
                <span>{t("ranks.field.period")}</span>
                <span className="ranks-select">
                  <select
                    value={view.period}
                    onChange={(event) =>
                      update({ period: event.target.value as RanksView["period"] })
                    }
                  >
                    {periods.map((period) => (
                      <option key={period} value={period}>
                        {t(periodKeys[period])}
                      </option>
                    ))}
                  </select>
                </span>
              </label>
            </>
          )}
          {player && (
            <label className="ranks-check">
              <input
                type="checkbox"
                checked={friends}
                onChange={(event) => update({ friends: event.target.checked })}
              />
              <span>{t("ranks.field.friends")}</span>
            </label>
          )}
        </div>
        {view.tab === "levels" && view.level && (
          <Histograms level={view.level} online={online} best={levelBest} t={t} locale={locale} />
        )}
        {(!player?.showOnLeaderboards || (board && !board.me)) && !empty && (
          <p className="ranks-mine">
            {!player ? (
              <>
                {t("ranks.signedOut")}{" "}
                <button
                  ref={signInButton}
                  type="button"
                  className="ranks-link-button"
                  onClick={() => setSignIn((value) => value + 1)}
                >
                  {t("ranks.signIn")}
                </button>
              </>
            ) : !player.showOnLeaderboards ? (
              <>
                {t("ranks.private")} <a href="/settings#privacy">{t("ranks.privateLink")}</a>
              </>
            ) : (
              t("ranks.noRank")
            )}
          </p>
        )}
        {player?.showOnLeaderboards && board?.me && myTop !== null && (
          <Standing
            userId={board.me.userId}
            handle={board.me.handle}
            rank={board.me.rank}
            total={board.total}
            top={myTop}
            t={t}
            locale={locale}
          />
        )}
        {load.state === "loading" ? (
          late ? (
            <p className="ranks-quiet" role="status">
              {t("ranks.loading")}
            </p>
          ) : null
        ) : load.state === "offline" ? (
          <p className="ranks-quiet" role="status">
            {t("ranks.offline")}
          </p>
        ) : load.state === "missing" ? (
          <p className="ranks-quiet" role="status">
            {t(view.tab === "daily" ? "ranks.missingDaily" : "ranks.missing")}
          </p>
        ) : load.state === "error" ? (
          <p className="ranks-quiet" role="alert">
            {t("ranks.failed")}{" "}
            <button
              type="button"
              className="ranks-link-button"
              onClick={() => setAttempt((value) => value + 1)}
            >
              {t("common.retry")}
            </button>
          </p>
        ) : (
          <Table
            board={load.value}
            view={shown}
            caption={caption}
            userId={player?.id ?? null}
            more={() => void more()}
            busy={busy}
            t={t}
            locale={locale}
          />
        )}
      </div>
    </div>
  );
}
