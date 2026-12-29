import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { type ApiTypes, api, errorText, mutation, result } from "../../lib/api";
import { getPlayer } from "../../state/player";
import { TraceAvatar } from "../ranks/avatar";
import { useFriendWords } from "./words";
import "./friends.css";

type View = {
  friends: ApiTypes["Friend"][];
  next: string | null;
  requests: ApiTypes["FriendRequests"];
};
type Action = "accept" | "decline" | "cancel" | "remove";

/** This private list is mounted with the current account ID as its React key. */
export function FriendsSettings({ userId }: { userId: string }) {
  const t = useFriendWords();
  const section = useRef<HTMLElement>(null);
  const generation = useRef(0);
  const pendingFocus = useRef<number | null>(null);
  const [view, setView] = useState<View>();
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const current = (value: number) => generation.current === value && getPlayer()?.id === userId;
  const load = async () => {
    const own = ++generation.current;
    setBusy(true);
    setError("");
    try {
      const [friends, requests] = await Promise.all([
        api
          .GET("/v1/me/friends", { cache: "no-store", signal: AbortSignal.timeout(10_000) })
          .then(result),
        api
          .GET("/v1/me/friend-requests", { cache: "no-store", signal: AbortSignal.timeout(10_000) })
          .then(result),
      ]);
      if (current(own)) {
        setView({ friends: friends.items, next: friends.nextCursor ?? null, requests });
        return own;
      }
    } catch (cause) {
      if (current(own)) setError(errorText(cause));
    } finally {
      if (current(own)) setBusy(false);
    }
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: The account key owns this list and its request generation.
  useEffect(() => {
    void load();
    return () => {
      generation.current++;
      pendingFocus.current = null;
    };
  }, [userId]);
  useLayoutEffect(() => {
    const own = pendingFocus.current;
    if (own === null || busy || !view || !notice) return;
    pendingFocus.current = null;
    if (generation.current !== own || getPlayer()?.id !== userId) return;
    const next = section.current?.querySelector<HTMLElement>("button:not(:disabled)");
    (next ?? section.current?.querySelector<HTMLElement>("h2"))?.focus();
  }, [busy, view, notice, userId]);
  const act = async (action: Action, id: string) => {
    if (busy || getPlayer()?.id !== userId) return;
    const own = generation.current;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      if (action === "accept")
        result(
          await api.POST("/v1/me/friend-requests/{id}/accept", {
            ...mutation,
            params: { path: { id }, header: mutation.params.header },
            signal: AbortSignal.timeout(10_000),
          }),
        );
      else if (action === "remove")
        result(
          await api.DELETE("/v1/me/friends/{userId}", {
            ...mutation,
            params: { path: { userId: id }, header: mutation.params.header },
            signal: AbortSignal.timeout(10_000),
          }),
        );
      else
        result(
          await api.DELETE("/v1/me/friend-requests/{id}", {
            ...mutation,
            params: { path: { id }, header: mutation.params.header },
            signal: AbortSignal.timeout(10_000),
          }),
        );
      if (!current(own)) return;
      const refreshed = await load();
      if (refreshed === undefined || !current(refreshed)) return;
      pendingFocus.current = refreshed;
      setNotice(
        t(
          action === "accept"
            ? "friends.added"
            : action === "remove"
              ? "friends.removed"
              : "friends.cancelled",
        ),
      );
    } catch (cause) {
      if (current(own)) {
        setError(errorText(cause));
        setBusy(false);
      }
    }
  };
  const more = async () => {
    if (busy || !view?.next || getPlayer()?.id !== userId) return;
    const own = generation.current;
    setBusy(true);
    setError("");
    try {
      const found = result(
        await api.GET("/v1/me/friends", {
          params: { query: { cursor: view.next } },
          cache: "no-store",
          signal: AbortSignal.timeout(10_000),
        }),
      );
      if (current(own))
        setView((previous) =>
          previous
            ? {
                ...previous,
                next: found.nextCursor ?? null,
                friends: [
                  ...previous.friends,
                  ...found.items.filter(
                    (item) => !previous.friends.some((prior) => prior.userId === item.userId),
                  ),
                ],
              }
            : previous,
        );
    } catch (cause) {
      if (current(own)) setError(errorText(cause));
    } finally {
      if (current(own)) setBusy(false);
    }
  };
  const identity = (friend: ApiTypes["Friend"]) => (
    <div className="friend-who">
      <TraceAvatar id={friend.userId} className="friend-avatar" />
      <div className="friend-identity">
        <strong>{friend.handle}</strong>
        {friend.displayName && friend.displayName !== friend.handle && (
          <span>{friend.displayName}</span>
        )}
      </div>
    </div>
  );
  return (
    <section
      ref={section}
      id="friends"
      className="friends-settings"
      aria-labelledby="friends-title"
      aria-busy={busy}
    >
      <h2 id="friends-title" tabIndex={-1}>
        {t("friends.title")}
      </h2>
      <p className="friends-help">{t("friends.help")}</p>
      {busy && <p role="status">{t("friends.loading")}</p>}
      {error && (
        <div role="alert">
          <p>{error}</p>
          <button
            type="button"
            className="btn btn-secondary"
            disabled={busy}
            onClick={() => void load()}
          >
            {t("friends.retry")}
          </button>
        </div>
      )}
      {notice && <p role="status">{notice}</p>}
      {view && (
        <>
          <h3>{t("friends.incoming")}</h3>
          {view.requests.incoming.length ? (
            <ul>
              {view.requests.incoming.map((request) => (
                <li key={request.id}>
                  {identity(request.from)}
                  <div className="friend-actions">
                    <button
                      type="button"
                      className="btn btn-secondary"
                      disabled={busy}
                      onClick={() => void act("accept", request.id)}
                    >
                      {t("friends.accept")}
                    </button>
                    <button
                      type="button"
                      className="btn btn-text"
                      disabled={busy}
                      onClick={() => void act("decline", request.id)}
                    >
                      {t("friends.decline")}
                    </button>
                  </div>
                </li>
              ))}
            </ul>
          ) : (
            <p className="friends-empty">{t("friends.noIncoming")}</p>
          )}
          <h3>{t("friends.outgoing")}</h3>
          {view.requests.outgoing.length ? (
            <ul>
              {view.requests.outgoing.map((request) => (
                <li key={request.id}>
                  {identity(request.to)}
                  <button
                    type="button"
                    className="btn btn-text"
                    disabled={busy}
                    onClick={() => void act("cancel", request.id)}
                  >
                    {t("friends.cancel")}
                  </button>
                </li>
              ))}
            </ul>
          ) : (
            <p className="friends-empty">{t("friends.noOutgoing")}</p>
          )}
          <h3>{t("friends.accepted")}</h3>
          {view.friends.length ? (
            <ul>
              {view.friends.map((friend) => (
                <li key={friend.userId}>
                  {identity(friend)}
                  <button
                    type="button"
                    className="btn btn-text"
                    disabled={busy}
                    onClick={() => void act("remove", friend.userId)}
                  >
                    {t("friends.remove")}
                  </button>
                </li>
              ))}
            </ul>
          ) : (
            <p className="friends-empty">{t("friends.empty")}</p>
          )}
          {view.next && (
            <button
              type="button"
              className="btn btn-text friends-more"
              disabled={busy}
              onClick={() => void more()}
            >
              {t("friends.more")}
            </button>
          )}
        </>
      )}
    </section>
  );
}
