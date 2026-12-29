import { formatNumber, localeFromPath, localePath } from "@cogore/i18n";
import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { type ApiTypes, api, result } from "../../lib/api";
import { dailyDay, dailyNumber } from "../../lib/daily-number";
import { type MessageKey, type Translate, useMessages } from "../../lib/i18n";
import { metricValue } from "../../lib/metrics";
import { localDB } from "../../state/local";
import { loadPlayer, usePlayer } from "../../state/player";
import {
  accountStreak,
  localPassDays,
  readSeenStreak,
  rememberStreak,
  type StreakView,
  streakFromDays,
} from "../../state/streak";
import { AccountControl } from "../auth/AccountControl";
import { TypeGlyph } from "../map/TypeGlyph";
import { useCountUp } from "../map/useCountUp";
import { TraceAvatar } from "../ranks/avatar";
import { runColumnKeys, runText, shownRunColumns, topPercent } from "../ranks/data";
import { StarPads, StreakLine } from "./DailyStatus";
import { type DailyFiles, loadDaily, remainingSeconds } from "./data";
import { useWeeklyGoal, WeeklyGoalPads } from "./WeeklyGoal";
import "./daily.css";

const Play = lazy(() => import("../play/Play"));
type Filter = "global" | "country" | "friends";
const filters: { id: Filter; label: MessageKey }[] = [
  { id: "global", label: "daily.global" },
  { id: "country", label: "daily.country" },
  { id: "friends", label: "daily.friends" },
];
const two = (value: number) => String(value).padStart(2, "0");
const countdown = (left: number) =>
  `${two(Math.floor(left / 3600))}:${two(Math.floor((left % 3600) / 60))}:${two(left % 60)}`;

/** The site header belongs to the page, not to the game: it hides while the board is open. */
function markPlaying(on: boolean) {
  if (on) document.documentElement.dataset.dailyPlaying = "";
  else delete document.documentElement.dataset.dailyPlaying;
}

export default function DailyApp() {
  const { t, locale } = useMessages();
  const [files, setFiles] = useState<DailyFiles | null>(null),
    [playing, setPlaying] = useState(false);
  const [error, setProblem] = useState<MessageKey | "">("");
  const [archive, setArchive] = useState<ApiTypes["Daily"][]>([]),
    [cursor, setCursor] = useState<string | null>(null);
  const [stars, setStars] = useState<Record<string, number>>({});
  const [own, setOwn] = useState<{ userId: string; value: ApiTypes["DailyPlayerResult"] } | null>(
      null,
    ),
    [rankedView, setRanks] = useState<{ key: string; value: ApiTypes["Leaderboard"] } | null>(null);
  const [filter, setFilter] = useState<Filter>("global"),
    [left, setLeft] = useState<number | null>(null);
  const [localResult, setLocalResult] = useState(false),
    [revision, setRevision] = useState(0);
  const [busy, setBusy] = useState(false);
  const [checked, setChecked] = useState(false);
  // The server HTML of the page is the JS-off view; this app renders only in the browser.
  const [mounted, setMounted] = useState(false);
  const [streak, setStreak] = useState<{ view: StreakView; device: boolean } | null>(null);
  const selected = useRef<number | null>(null),
    request = useRef(0),
    lastMidnight = useRef(""),
    playingRef = useRef(false);
  const player = usePlayer();
  // RET-18: the weekly goal pads, for a signed-in player on a live Daily only.
  const goal = useWeeklyGoal(
    checked ? (player?.id ?? null) : null,
    files?.online ?? false,
    revision,
  );
  const refresh = useCallback(async () => {
    const generation = ++request.current;
    setProblem("");
    setBusy(true);
    try {
      const found = await loadDaily(selected.current, localeFromPath(location.pathname));
      if (generation !== request.current) return;
      setFiles((current) =>
        playingRef.current && current
          ? { ...current, day: found.day, online: found.online, receivedAt: found.receivedAt }
          : found,
      );
      // Give a fresh /daily navigation its own offline URL, without changing its board.
      selected.current = found.day.n;
      history.replaceState(
        null,
        "",
        localePath(`/daily/${found.day.n}`, localeFromPath(location.pathname)),
      );
      document.getElementById("daily-initial")?.setAttribute("hidden", "");
      setRevision((value) => value + 1);
    } catch {
      if (generation === request.current) setProblem("daily.unavailable");
    } finally {
      if (generation === request.current) setBusy(false);
    }
  }, []);
  useEffect(() => {
    const last = location.pathname.split("/").filter(Boolean).at(-1);
    selected.current = last && /^[1-9][0-9]{0,9}$/.test(last) ? Number(last) : null;
    setMounted(true);
    void loadPlayer().finally(() => setChecked(true));
    void refresh();
    const online = () => {
      void refresh();
    };
    const offline = () => setFiles((current) => (current ? { ...current, online: false } : null));
    const visible = () => {
      if (!document.hidden) void refresh();
    };
    window.addEventListener("online", online);
    window.addEventListener("offline", offline);
    document.addEventListener("visibilitychange", visible);
    return () => {
      request.current++;
      markPlaying(false);
      window.removeEventListener("online", online);
      window.removeEventListener("offline", offline);
      document.removeEventListener("visibilitychange", visible);
    };
  }, [refresh]);
  useEffect(() => {
    if (!files?.online) {
      setLeft(null);
      return;
    }
    const update = () => {
      const value = remainingSeconds(
        files.day.closesAt,
        files.day.serverTime,
        files.receivedAt,
        performance.now(),
      );
      setLeft(value);
      if (
        value === 0 &&
        lastMidnight.current !== files.day.closesAt &&
        Date.parse(files.day.serverTime) < Date.parse(files.day.closesAt)
      ) {
        lastMidnight.current = files.day.closesAt;
        if (!playing) {
          selected.current = null;
          void refresh();
        } else setRevision((count) => count + 1);
      }
    };
    update();
    const timer = window.setInterval(update, 1000);
    return () => clearInterval(timer);
  }, [files, playing, refresh]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: Each completed upload refreshes archive stars.
  useEffect(() => {
    let cancelled = false;
    void api
      .GET("/v1/daily", { cache: "no-store" })
      .then(result)
      .then((found) => {
        if (!cancelled) {
          setArchive(found.items);
          setCursor(found.nextCursor ?? null);
        }
      })
      .catch(() => {});
    void localDB()
      .then((db) => db.getAll("progress"))
      .then((rows) => {
        if (!cancelled) setStars(Object.fromEntries(rows.map((row) => [row.levelRef, row.stars])));
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [revision]);
  // RET-02: the account streak. RET-12: a guest keeps a local streak from local passes.
  // biome-ignore lint/correctness/useExhaustiveDependencies: Each upload or new result can change the streak.
  useEffect(() => {
    if (!checked) return;
    let cancelled = false;
    const today = dailyNumber() ?? 0;
    if (player)
      void api
        .GET("/v1/me/progression", { cache: "no-store" })
        .then(result)
        .then((found) => {
          if (cancelled) return;
          const view = accountStreak(found.streak, today, readSeenStreak(), player.id);
          rememberStreak(found.streak, player.id);
          setStreak({ view, device: false });
        })
        .catch(() => {
          if (!cancelled) setStreak(null);
        });
    else
      void localDB()
        .then((db) => db.getAll("progress"))
        .then((rows) => {
          if (!cancelled)
            setStreak({ view: streakFromDays(localPassDays(rows), today), device: true });
        })
        .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [checked, player, revision]);
  useEffect(() => {
    const changed = () => setRevision((value) => value + 1);
    document.addEventListener("cogore:outbox", changed);
    return () => document.removeEventListener("cogore:outbox", changed);
  }, []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: Refresh after each upload or explicit rank refresh.
  useEffect(() => {
    let cancelled = false;
    setOwn(null);
    setRanks(null);
    if (!files?.online) return;
    const n = files.day.n;
    if (player)
      void api
        .GET("/v1/me/daily/{n}", { params: { path: { n } }, cache: "no-store" })
        .then(result)
        .then((found) => {
          if (!cancelled) setOwn({ userId: player.id, value: found });
        })
        .catch(() => {});
    if ((filter === "country" && !player?.country) || (filter === "friends" && !player))
      return () => {
        cancelled = true;
      };
    const query =
      filter === "country" && player?.country
        ? { country: player.country }
        : filter === "friends"
          ? { friends: 1 }
          : {};
    void api
      .GET("/v1/leaderboards/{scope}", {
        params: { path: { scope: `daily:${n}` }, query },
        cache: "no-store",
      })
      .then(result)
      .then((found) => {
        if (!cancelled) setRanks({ key: `${player?.id ?? "guest"}:${filter}:${n}`, value: found });
      })
      .catch(() => {
        if (!cancelled) setProblem("daily.unavailable");
      });
    return () => {
      cancelled = true;
    };
  }, [files, player, filter, revision]);
  const more = async () => {
    if (!cursor || busy) return;
    setBusy(true);
    try {
      const found = result(
        await api.GET("/v1/daily", { params: { query: { cursor } }, cache: "no-store" }),
      );
      setArchive((old) => [
        ...old,
        ...found.items.filter((item) => !old.some((other) => other.n === item.n)),
      ]);
      setCursor(found.nextCursor ?? null);
    } catch {
      setProblem("daily.unavailable");
    } finally {
      setBusy(false);
    }
  };
  const play = (on: boolean) => {
    playingRef.current = on;
    markPlaying(on);
    setPlaying(on);
    if (!on) setRevision((value) => value + 1);
  };
  const built = files ? Object.values(files.core.levels)[0] : null;
  const words = built && files ? files.text.levels[built.spec.id] : null;
  const prices = built && files ? files.core.prices[built.spec.priceTable] : null;
  const parts = files?.core.catalog.parts;
  const catalog = useMemo(() => (parts ? Object.values(parts) : []), [parts]);
  const ownResult =
    own && own.userId === player?.id && own.value.dailyNumber === files?.day.n ? own.value : null;
  const ranks =
    rankedView?.key === `${player?.id ?? "guest"}:${filter}:${files?.day.n}`
      ? rankedView.value
      : null;
  const rows = ranks
    ? [
        ...ranks.items,
        ...(ranks.me && !ranks.items.some((row) => row.userId === ranks.me?.userId)
          ? [ranks.me]
          : []),
      ]
    : [];
  // RET-09: the player's rank after a ranked pass, out of all ranked players.
  const myRank = ownResult?.ranked && ranks?.me && filter === "global" ? ranks.me.rank : undefined;
  const myTop = myRank === undefined ? null : topPercent(myRank, ranks?.total);
  const runColumns = shownRunColumns(rows);
  // With no result at all there is no table and no filter, only an invitation while it is open.
  const noRanks = !files?.online || (filter === "global" && !rows.length);
  const firstRank = noRanks && ranks !== null && left !== null && left > 0;
  const dayStars = files ? (stars[`daily:${files.day.n}`] ?? 0) : 0;
  const number = (value: number) => formatNumber(value, locale);
  const runLine = (run: ApiTypes["RunSummary"]) =>
    [
      t("progress.score", { score: number(run.score) }),
      metricValue("cost", run.costUsdMonth),
      `p99 ${metricValue("p99", run.p99Ms)}`,
      t("progress.parts", { count: run.parts }),
    ].join(" · ");
  if (!mounted) return null;
  if (playing && files && built && words && prices)
    return (
      <section className="daily-playing">
        <Suspense fallback={<p role="status">{t("daily.loading")}</p>}>
          <Play
            level={built}
            words={words}
            prices={prices}
            catalog={catalog}
            next={null}
            daily={{
              n: files.day.n,
              back: () => play(false),
              onResult: () => {
                setLocalResult(true);
                setRevision((value) => value + 1);
              },
            }}
          />
        </Suspense>
      </section>
    );
  const type = built?.spec.type;
  return (
    <section className="daily-page" aria-busy={busy}>
      {error && (
        <p className="daily-alert" role="alert">
          {t(error)}{" "}
          <button type="button" className="btn btn-secondary" onClick={() => void refresh()}>
            <Icon name="reset" />
            {t("daily.retry")}
          </button>
        </p>
      )}
      {!files && !error && (
        <div className="daily-loading" role="status">
          <span className="daily-loading-pad" aria-hidden="true" />
          {t("daily.loading")}
        </div>
      )}
      {files && built && words && (
        <div className="daily-top">
          <div className="daily-intro">
            <p className="daily-meta">
              <time className="daily-date" dateTime={files.day.date}>
                {dailyDay(files.day.n, locale)}
              </time>
              {type && (
                <span className="daily-type">
                  <TypeGlyph type={type} />
                  {t(`level.type.${type}` as MessageKey)}
                </span>
              )}
            </p>
            <h1>{words.title}</h1>
            <p className="daily-brief">{words.brief}</p>
            {!files.online ? (
              <p className="daily-note" role="status">
                {t("daily.offline")}
              </p>
            ) : left === 0 ? (
              <p className="daily-note">{t("daily.closed")}</p>
            ) : null}
          </div>
          <figure className="daily-board">
            <img
              className="daily-preview"
              crossOrigin="anonymous"
              src={files.day.packUrls[locale === "en" ? "preview" : `preview-${locale}`]}
              alt={t("daily.preview")}
              width="960"
              height="540"
            />
            <figcaption className="daily-board-label" aria-hidden="true">
              {t("daily.preview")}
            </figcaption>
          </figure>
          <div className="daily-act">
            <div className="daily-actions">
              <button
                type="button"
                className="btn btn-primary btn-lg daily-play"
                onClick={() => play(true)}
              >
                <Icon name="run" />
                {t("daily.play")}
              </button>
              <p className="daily-rules">
                <span>{player ? t("daily.rules") : t("daily.signin")}</span>
                <span className="daily-account">
                  <AccountControl />
                </span>
              </p>
            </div>
            {(localResult || dayStars > 0) && (
              <div className="daily-result" data-daily-result>
                <p role="status">
                  <span>
                    {!player
                      ? t("daily.local")
                      : ownResult?.ranked
                        ? t("daily.ranked")
                        : t("daily.syncing")}
                  </span>
                  <StarPads count={dayStars} t={t} />
                </p>
                {myRank !== undefined && (
                  <p className="daily-rank" data-daily-rank>
                    <RankLine rank={myRank} total={ranks?.total} top={myTop} t={t} />
                  </p>
                )}
                {ownResult?.ranked && <p className="daily-run">{runLine(ownResult.ranked)}</p>}
                {ownResult?.bestPractice && (
                  <p className="daily-run">
                    <span className="daily-run-label">{t("daily.practice")}</span>
                    <span className="daily-run-values">{runLine(ownResult.bestPractice)}</span>
                  </p>
                )}
              </div>
            )}
          </div>
          <div className="daily-facts">
            {files.online && left !== null && left > 0 && <Countdown left={left} t={t} />}
            <StreakLine streak={streak?.view ?? null} device={streak?.device ?? false} t={t} />
            <WeeklyGoalPads goal={goal} t={t} />
          </div>
        </div>
      )}
      {firstRank && <p className="daily-empty">{t("daily.emptyRanks")}</p>}
      {files && !noRanks && (
        <section className="daily-section" aria-labelledby="daily-ranks">
          <div className="daily-section-head">
            <h2 id="daily-ranks">{t("daily.ranks")}</h2>
            <button
              type="button"
              className="btn btn-text daily-refresh"
              onClick={() => setRevision((value) => value + 1)}
            >
              <Icon name="reset" />
              <span className="daily-refresh-label">{t("daily.refresh")}</span>
            </button>
          </div>
          <fieldset className="daily-filters" aria-label={t("daily.ranks")}>
            {filters.map((item) => (
              <button
                key={item.id}
                type="button"
                className="daily-filter"
                aria-pressed={filter === item.id}
                onClick={() => setFilter(item.id)}
              >
                {t(item.label)}
              </button>
            ))}
          </fieldset>
          {filter === "country" && !player?.country ? (
            <p className="daily-empty">{t("daily.noCountry")}</p>
          ) : filter === "friends" && !player ? (
            <p className="daily-empty">{t("daily.guestFriends")}</p>
          ) : !ranks ? null : !rows.length ? (
            <p className="daily-empty">{t("ranks.emptyFilter")}</p>
          ) : (
            <div className="daily-table">
              <table>
                <thead>
                  <tr>
                    <th scope="col">{t("daily.rank")}</th>
                    <th scope="col">{t("daily.player")}</th>
                    <th scope="col" className="daily-num">
                      {t("daily.score")}
                    </th>
                    {runColumns.map((column) => (
                      <th key={column} scope="col" className="daily-num">
                        {t(runColumnKeys[column])}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {rows.map((row, index) => (
                    <tr
                      key={row.userId}
                      data-current={row.userId === player?.id ? "true" : undefined}
                      style={{ "--i": Math.min(index, 12) } as React.CSSProperties}
                    >
                      <td>
                        <span
                          className="daily-rank-pad"
                          data-top={row.rank === 1 ? "first" : row.rank <= 3 ? "podium" : undefined}
                        >
                          {number(row.rank)}
                        </span>
                      </td>
                      <th scope="row">
                        <span className="daily-player">
                          <TraceAvatar id={row.userId} />
                          <span className="daily-handle">{row.handle}</span>
                          {row.userId === player?.id && (
                            <span className="daily-you">{t("daily.you")}</span>
                          )}
                        </span>
                      </th>
                      <td className="daily-num">{number(Math.round(row.score))}</td>
                      {runColumns.map((column) => (
                        <td key={column} className="daily-num">
                          {runText(row, column, locale)}
                        </td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>
      )}
      {(archive.length > 0 || cursor) && (
        <section className="daily-section" aria-labelledby="daily-archive">
          <h2 id="daily-archive">{t("daily.archive")}</h2>
          <nav className="daily-archive" aria-label={t("daily.archive")}>
            {archive
              .filter((day) => day.packUrls[locale])
              .map((day, index) => {
                const earned = stars[`daily:${day.n}`] ?? 0;
                return (
                  <a
                    key={day.n}
                    className="daily-day"
                    href={localePath(`/daily/${day.n}`, locale)}
                    aria-current={day.n === files?.day.n ? "page" : undefined}
                    data-stars={earned}
                    style={
                      { "--fill": earned / 3, "--i": Math.min(index, 12) } as React.CSSProperties
                    }
                  >
                    <span className="daily-day-pad" aria-hidden="true">
                      <span className="daily-day-n">{Number(day.date.slice(8))}</span>
                      <span className="daily-day-fill">
                        <span className="daily-day-n">{Number(day.date.slice(8))}</span>
                      </span>
                    </span>
                    <time dateTime={day.date}>
                      <span className="sr-only">{dailyDay(day.n, locale)}</span>
                      <span aria-hidden="true">{dailyDay(day.n, locale, { month: "short" })}</span>
                    </time>
                    <StarPads count={earned} t={t} />
                  </a>
                );
              })}
          </nav>
          {cursor && (
            <button
              type="button"
              className="btn btn-secondary daily-more"
              disabled={busy}
              onClick={() => void more()}
            >
              {t("daily.more")}
            </button>
          )}
        </section>
      )}
    </section>
  );
}

/** "Next board in 02:32:37": the words stay one line; the time is the large part. */
function Countdown({ left, t }: { left: number; t: Translate }) {
  const [before = "", after = ""] = t("progress.nextDaily", { time: "\u0000" }).split("\u0000");
  return (
    <p className="daily-fact daily-countdown">
      {before && <span className="daily-fact-label">{before}</span>}
      <span className="daily-countdown-time">{countdown(left)}</span>
      {after && <span className="daily-fact-label">{after}</span>}
    </p>
  );
}

/** RET-09: the rank line. The rank counts up to its value when it first shows. */
function RankLine({
  rank,
  total,
  top,
  t,
}: {
  rank: number;
  total: number | undefined;
  top: number | null;
  t: Translate;
}) {
  const { locale } = useMessages();
  const shown = useCountUp(rank);
  const number = (value: number) => formatNumber(value, locale);
  return top !== null && total !== undefined
    ? t("progress.rankOf", { rank: number(shown), total: number(total), percent: number(top) })
    : t("progress.rank", { rank: number(shown) });
}
