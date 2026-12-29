import { useCallback, useEffect, useId, useRef, useState } from "react";
import { type ApiTypes, api, errorText, mutation, result } from "../../lib/api";
import { useMessages } from "../../lib/i18n";
import { getPlayer } from "../../state/player";
import { TraceAvatar } from "../ranks/avatar";

type Rival = ApiTypes["Rival"];
type Friend = ApiTypes["Friend"];
const most = 3;

/**
 * RET-18: the owner's rivals (up to 3 friends). Private: only the signed-in owner sees this
 * list, and the server HTML of the profile never has it. Mounted with the account ID as key.
 */
export function ProfileRivals({ userId }: { userId: string }) {
  const { t } = useMessages();
  const id = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const generation = useRef(0);
  const [rivals, setRivals] = useState<Rival[] | null>(null),
    [friends, setFriends] = useState<Friend[] | null>(null),
    [pick, setPick] = useState("");
  const [loading, setLoading] = useState(true),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [notice, setNotice] = useState("");
  const live = useCallback(
    (version: number) => generation.current === version && getPlayer()?.id === userId,
    [userId],
  );
  const load = useCallback(async () => {
    const version = ++generation.current;
    setLoading(true);
    setError("");
    const options = { cache: "no-store", signal: AbortSignal.timeout(10_000) } as const;
    // The friend list only feeds the picker: without it the rivals still show.
    const [own, others] = await Promise.allSettled([
      api.GET("/v1/me/rivals", options).then(result),
      api.GET("/v1/me/friends", options).then(result),
    ]);
    if (!live(version)) return;
    if (own.status === "fulfilled") setRivals(own.value.items);
    else setError(errorText(own.reason));
    if (others.status === "fulfilled") setFriends(others.value.items);
    setLoading(false);
  }, [live]);
  useEffect(() => {
    void load();
    return () => {
      generation.current++;
    };
  }, [load]);
  async function save(userIds: string[], done: string) {
    if (busy || loading || getPlayer()?.id !== userId) return;
    const version = ++generation.current;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      const found = result(
        await api.PUT("/v1/me/rivals", {
          ...mutation,
          body: { userIds },
          signal: AbortSignal.timeout(10_000),
        }),
      );
      if (!live(version)) return;
      setRivals(found.items);
      setPick("");
      setNotice(done);
      heading.current?.focus();
    } catch (cause) {
      if (live(version)) setError(errorText(cause));
    } finally {
      if (live(version)) setBusy(false);
    }
  }
  const chosen = new Set(rivals?.map((rival) => rival.userId));
  const choices = (friends ?? []).filter((friend) => !chosen.has(friend.userId));
  const room = rivals !== null && rivals.length < most;
  return (
    <section className="profile-rivals" aria-labelledby={`${id}-title`} aria-busy={loading || busy}>
      <h2 id={`${id}-title`} ref={heading} tabIndex={-1}>
        {t("rivals.title")}
      </h2>
      <p className="profile-rivals-help">{t("rivals.help")}</p>
      {loading && <p role="status">{t("rivals.loading")}</p>}
      {error && (
        <div className="profile-rivals-alert" role="alert">
          <p>{error}</p>
          {rivals === null && !loading && (
            <button type="button" className="btn btn-text" onClick={() => void load()}>
              {t("rivals.retry")}
            </button>
          )}
        </div>
      )}
      {rivals &&
        (rivals.length ? (
          <ul className="profile-rivals-list">
            {rivals.map((rival) => (
              <li key={rival.userId}>
                <span className="profile-rival-handle">
                  <TraceAvatar id={rival.userId} />@{rival.handle}
                </span>
                <button
                  type="button"
                  className="btn btn-text"
                  disabled={busy}
                  aria-label={t("rivals.removeName", { handle: rival.handle })}
                  onClick={() =>
                    void save(
                      rivals
                        .filter((item) => item.userId !== rival.userId)
                        .map((item) => item.userId),
                      t("rivals.removed"),
                    )
                  }
                >
                  {t("rivals.remove")}
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <p className="profile-rivals-empty">{t("rivals.empty")}</p>
        ))}
      {room && choices.length > 0 && (
        <div className="profile-rivals-add">
          <label className="profile-rivals-label" htmlFor={`${id}-pick`}>
            {t("rivals.choose")}
          </label>
          <div className="profile-rivals-pick">
            <span className="profile-rivals-select">
              <select
                id={`${id}-pick`}
                value={pick}
                onChange={(event) => setPick(event.target.value)}
              >
                <option value="">{t("rivals.pick")}</option>
                {choices.map((friend) => (
                  <option key={friend.userId} value={friend.userId}>
                    @{friend.handle}
                  </option>
                ))}
              </select>
            </span>
            <button
              type="button"
              className="btn btn-secondary"
              disabled={!pick || busy}
              onClick={() =>
                void save([...(rivals ?? []).map((item) => item.userId), pick], t("rivals.added"))
              }
            >
              {t("rivals.add")}
            </button>
          </div>
        </div>
      )}
      {room && friends !== null && choices.length === 0 && (
        <p className="profile-rivals-empty">
          {t("rivals.noFriends")} <a href="/settings#friends">{t("rivals.friendsLink")}</a>
        </p>
      )}
      {rivals !== null && !room && <p className="profile-rivals-empty">{t("rivals.full")}</p>}
      {notice && (
        <p className="profile-rivals-notice" role="status">
          {notice}
        </p>
      )}
    </section>
  );
}
