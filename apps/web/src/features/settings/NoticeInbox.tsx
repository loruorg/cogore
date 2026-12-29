import { type Messages, message } from "@cogore/i18n";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { type ApiTypes, api, mutation, result } from "../../lib/api";
import { getPlayer } from "../../state/player";

export type NoticeLevels = Record<string, { title: string; href: string }>;
type Page = ApiTypes["NoticePage"];

/** The account key owns replies, retained private data and focus requests. */
export function NoticeInbox({
  userId,
  refreshKey,
  texts,
  levels,
}: {
  userId: string;
  refreshKey: string;
  texts: Partial<Messages>;
  levels: NoticeLevels;
}) {
  const t = (key: keyof Messages) => message(key, texts);
  const heading = useRef<HTMLHeadingElement>(null);
  const generation = useRef(0);
  const request = useRef<AbortController | null>(null);
  const pendingFocus = useRef<number | null>(null);
  const inFlight = useRef(false);
  const [page, setPage] = useState<Page>();
  const [cursor, setCursor] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [error, setErrorKind] = useState<"offline" | "failed" | "pending" | "hidden">();
  const [status, setStatusKind] = useState<"read">();
  const live = (own: number) => generation.current === own && getPlayer()?.id === userId;
  const clear = () => {
    setPage(undefined);
    setStatusKind(undefined);
    setErrorKind(undefined);
  };
  const load = async (next: string | undefined, focus = false) => {
    request.current?.abort();
    const controller = new AbortController();
    request.current = controller;
    const own = ++generation.current;
    inFlight.current = true;
    setBusy(true);
    clear();
    setCursor(next);
    if (focus) pendingFocus.current = own;
    try {
      const reply = result(
        await api.GET("/v1/me/notices", {
          cache: "no-store",
          signal: AbortSignal.any([controller.signal, AbortSignal.timeout(10_000)]),
          ...(next === undefined ? {} : { params: { query: { cursor: next } } }),
        }),
      );
      if (live(own)) setPage(reply);
    } catch {
      if (live(own)) setErrorKind(navigator.onLine ? "failed" : "offline");
    } finally {
      if (live(own)) {
        inFlight.current = false;
        setBusy(false);
      }
    }
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: Account and consent identity own this request lifetime.
  useEffect(() => {
    void load(undefined);
    return () => {
      generation.current++;
      request.current?.abort();
      pendingFocus.current = null;
      inFlight.current = false;
    };
  }, [userId, refreshKey]);
  useLayoutEffect(() => {
    const own = pendingFocus.current;
    if (own === null || busy) return;
    pendingFocus.current = null;
    if (generation.current === own && getPlayer()?.id === userId) heading.current?.focus();
  }, [busy, userId]);
  async function read(id: string) {
    if (inFlight.current || getPlayer()?.id !== userId) return;
    const own = ++generation.current;
    const controller = new AbortController();
    request.current?.abort();
    request.current = controller;
    inFlight.current = true;
    setBusy(true);
    setErrorKind(undefined);
    setStatusKind(undefined);
    // A mark-read reply can reveal that a peer is now hidden or unresolved.
    // Remove retained labels before the request. Never merge a stale old page.
    setPage(undefined);
    pendingFocus.current = own;
    try {
      const reply = await api.POST("/v1/me/notices/{id}/read", {
        ...mutation,
        params: { path: { id }, header: mutation.params.header },
        signal: AbortSignal.any([controller.signal, AbortSignal.timeout(10_000)]),
      });
      if (!live(own)) return;
      if (reply.response.status === 409 && reply.error?.code === "notice.pending") {
        setErrorKind("pending");
        return;
      }
      if (reply.response.status === 404) {
        setErrorKind("hidden");
        return;
      }
      result(reply);
      const checked = result(
        await api.GET("/v1/me/notices", {
          cache: "no-store",
          signal: AbortSignal.any([controller.signal, AbortSignal.timeout(10_000)]),
          ...(cursor === undefined ? {} : { params: { query: { cursor } } }),
        }),
      );
      if (!live(own)) return;
      setPage(checked);
      setStatusKind("read");
    } catch {
      if (live(own)) setErrorKind(navigator.onLine ? "failed" : "offline");
    } finally {
      if (live(own)) {
        inFlight.current = false;
        setBusy(false);
      }
    }
  }
  return (
    <section className="notice-inbox" aria-labelledby="notice-inbox-title" aria-busy={busy}>
      <h3 id="notice-inbox-title" ref={heading} tabIndex={-1}>
        {t("settings.inbox.title")}
      </h3>
      <p className="setting-help">{t("settings.inbox.help")}</p>
      <p role="status">
        {busy
          ? t("settings.inbox.loading")
          : status === "read"
            ? t("settings.inbox.readSaved")
            : page?.pending
              ? t("settings.inbox.pending")
              : ""}
      </p>
      {error && (
        <p role="alert">
          {t(
            error === "offline"
              ? "errors.offline"
              : error === "pending"
                ? "settings.inbox.pending"
                : error === "hidden"
                  ? "settings.inbox.hidden"
                  : "settings.inbox.failed",
          )}
        </p>
      )}
      {page && !page.items.length && !page.pending && <p>{t("settings.inbox.empty")}</p>}
      {page && page.items.length > 0 && (
        <ul className="notice-list">
          {page.items.map((notice) => (
            <li key={notice.id}>
              <div className="notice-heading">
                <h4>
                  {t(
                    notice.kind === "reminderPaused"
                      ? "settings.inbox.paused"
                      : "settings.inbox.record",
                  )}
                </h4>
                <time dateTime={notice.createdAt}>
                  {new Intl.DateTimeFormat(undefined, { dateStyle: "medium" }).format(
                    new Date(notice.createdAt),
                  )}
                </time>
              </div>
              {notice.kind === "reminderPaused" ? (
                <p>{t("settings.notifications.paused")}</p>
              ) : (
                <ul className="notice-records">
                  {notice.records.map((record) => {
                    const level = levels[record.levelId];
                    return (
                      <li key={`${record.peer.userId}:${record.levelId}`}>
                        <a href={`/u/${encodeURIComponent(record.peer.handle)}`}>
                          {record.peer.displayName || record.peer.handle}
                        </a>
                        {level && <a href={level.href}>{level.title}</a>}
                        <span>
                          {record.metrics
                            .map((metric) =>
                              t(
                                metric === "cost"
                                  ? "settings.inbox.cost"
                                  : metric === "p99"
                                    ? "settings.inbox.p99"
                                    : "settings.inbox.parts",
                              ),
                            )
                            .join(", ")}
                        </span>
                      </li>
                    );
                  })}
                </ul>
              )}
              {notice.readAt ? (
                <p className="notice-read">{t("settings.inbox.read")}</p>
              ) : (
                <button type="button" disabled={busy} onClick={() => void read(notice.id)}>
                  {t("settings.inbox.markRead")}
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
      <div className="notice-actions">
        <button type="button" disabled={busy} onClick={() => void load(cursor, true)}>
          {t(error || page?.pending ? "common.retry" : "settings.inbox.refresh")}
        </button>
        {page?.nextCursor && (
          <button
            type="button"
            disabled={busy}
            onClick={() => void load(page.nextCursor ?? undefined, true)}
          >
            {t("settings.inbox.next")}
          </button>
        )}
        {cursor && (
          <button type="button" disabled={busy} onClick={() => void load(undefined, true)}>
            {t("settings.inbox.first")}
          </button>
        )}
      </div>
    </section>
  );
}
