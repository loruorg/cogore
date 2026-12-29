import { useEffect, useRef, useState } from "react";
import { api, errorText, mutation, result } from "../../lib/api";
import { getPlayer, usePlayer } from "../../state/player";
import { AuthSheet } from "../auth/AuthSheet";
import { useFriendWords } from "./words";
import "./friends.css";

type Target = { id: string; handle: string };
type Relation = "loading" | "none" | "incoming" | "outgoing" | "friend";
function same(left: Target | null, right: Target | null) {
  return !!left && !!right && left.id === right.id && left.handle === right.handle;
}
function before(id: string) {
  if (!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(id))
    throw Error("The profile ID is invalid.");
  const value = BigInt(`0x${id.replaceAll("-", "")}`);
  if (value === 0n) return {};
  const hex = (value - 1n).toString(16).padStart(32, "0");
  return {
    cursor: `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`,
  };
}

/** Keep this owner mounted while sign-in rechecks the checked profile. */
export function FriendRequestButton({
  target,
  checking,
}: {
  target: Target | null;
  checking: boolean;
}) {
  const t = useFriendWords();
  const player = usePlayer();
  const trigger = useRef<HTMLButtonElement>(null);
  const container = useRef<HTMLDivElement>(null);
  const focusFrame = useRef<number | undefined>(undefined);
  const returnFocus = useRef(false);
  const latest = useRef({ target, checking, userId: player?.id });
  latest.current = { target, checking, userId: player?.id };
  const generation = useRef(0);
  const [auth, setAuth] = useState(false);
  const [relation, setRelation] = useState<Relation>("loading");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    if (auth || !returnFocus.current) return;
    const frame = requestAnimationFrame(() => {
      focusFrame.current = undefined;
      returnFocus.current = false;
      const fallback = container.current
        ?.closest(".profile-actions")
        ?.querySelector<HTMLElement>('a[href="/settings"]');
      (trigger.current ?? fallback)?.focus();
    });
    focusFrame.current = frame;
    return () => {
      cancelAnimationFrame(frame);
      if (focusFrame.current === frame) focusFrame.current = undefined;
    };
  }, [auth]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: IDs, handle and retry define the checked lookup, not object identity.
  useEffect(() => {
    const own = ++generation.current;
    setBusy(false);
    setError("");
    setRelation("loading");
    if (!target || checking) return;
    if (!player || player.id === target.id) {
      setRelation("none");
      return;
    }
    const account = player.id;
    const selected = { ...target };
    const abort = new AbortController();
    const valid = () =>
      !abort.signal.aborted &&
      generation.current === own &&
      getPlayer()?.id === account &&
      !latest.current.checking &&
      same(latest.current.target, selected);
    void Promise.all([
      // The UUID keyset starts immediately before this checked target. One
      // bounded page proves membership without downloading the whole list.
      api
        .GET("/v1/me/friends", {
          params: { query: before(selected.id) },
          cache: "no-store",
          signal: AbortSignal.any([abort.signal, AbortSignal.timeout(10_000)]),
        })
        .then(result),
      api
        .GET("/v1/me/friend-requests", {
          cache: "no-store",
          signal: AbortSignal.any([abort.signal, AbortSignal.timeout(10_000)]),
        })
        .then(result),
    ])
      .then(([friends, requests]) => {
        if (!valid()) return;
        setRelation(
          friends.items.some((friend) => friend.userId === selected.id)
            ? "friend"
            : requests.incoming.some((request) => request.from.userId === selected.id)
              ? "incoming"
              : requests.outgoing.some((request) => request.to.userId === selected.id)
                ? "outgoing"
                : "none",
        );
      })
      .catch((cause) => {
        if (valid()) setError(errorText(cause));
      });
    return () => {
      abort.abort();
      generation.current++;
    };
  }, [target?.id, target?.handle, checking, player?.id, retry]);
  const send = async () => {
    const selected = latest.current.target;
    const account = getPlayer()?.id;
    if (
      !selected ||
      latest.current.checking ||
      !account ||
      account !== latest.current.userId ||
      selected.id === account ||
      busy ||
      relation !== "none"
    )
      return;
    const own = generation.current;
    setBusy(true);
    setError("");
    try {
      const sent = result(
        await api.POST("/v1/me/friend-requests", {
          ...mutation,
          body: { handle: selected.handle, expectedUserId: selected.id },
          signal: AbortSignal.timeout(10_000),
        }),
      );
      if (
        generation.current !== own ||
        getPlayer()?.id !== account ||
        latest.current.checking ||
        !same(latest.current.target, selected)
      )
        return;
      if (
        sent.from.userId !== account ||
        sent.to.userId !== selected.id ||
        sent.to.handle !== selected.handle
      )
        throw Error("The friend request target changed.");
      setRelation("outgoing");
    } catch (cause) {
      if (
        generation.current === own &&
        getPlayer()?.id === account &&
        same(latest.current.target, selected)
      )
        setError(errorText(cause));
    } finally {
      if (generation.current === own && getPlayer()?.id === account) setBusy(false);
    }
  };
  const closeAuth = () => {
    returnFocus.current = true;
    setAuth(false);
  };
  const openAuth = () => {
    if (focusFrame.current !== undefined) cancelAnimationFrame(focusFrame.current);
    focusFrame.current = undefined;
    returnFocus.current = false;
    setAuth(true);
  };
  return (
    <>
      <div className="friend-entry" ref={container}>
        {target && player?.id !== target.id && (
          <>
            {!player ? (
              <button
                ref={trigger}
                type="button"
                className="btn btn-secondary"
                disabled={checking}
                onClick={openAuth}
              >
                {t("friends.signIn")}
              </button>
            ) : relation === "friend" ? (
              <p className="friend-state" role="status">
                {t("friends.connected")}
              </p>
            ) : relation === "outgoing" ? (
              <p className="friend-state" role="status">
                {t("friends.sent")}
              </p>
            ) : relation === "incoming" ? (
              <a href="/settings#friends">{t("friends.review")}</a>
            ) : (
              <button
                ref={trigger}
                type="button"
                className="btn btn-secondary"
                disabled={busy || checking || relation === "loading"}
                onClick={() => void send()}
              >
                {t(relation === "loading" ? "friends.loading" : "friends.send")}
              </button>
            )}
            {error && (
              <div role="alert">
                <p>{error}</p>
                <button
                  type="button"
                  className="btn btn-text"
                  disabled={busy || checking}
                  onClick={() => setRetry((value) => value + 1)}
                >
                  {t("friends.retry")}
                </button>
              </div>
            )}
          </>
        )}
      </div>
      {auth && <AuthSheet close={closeAuth} />}
    </>
  );
}
