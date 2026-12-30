import { useCallback, useEffect, useId, useRef, useState } from "react";
import { type ApiTypes, api, mutation, result } from "../../lib/api";
import { useMessages } from "../../lib/i18n";
import { getPlayer } from "../../state/player";
import "./discord.css";

const endpoint = "/v1/me/discord";
const invite = "https://discord.gg/K24QTg5nsn";

/** The role names on the server. They are the same in every language there. */
const paths = [
  ["pretraining", "Pretraining"],
  ["training-infrastructure", "Training infrastructure"],
  ["inference", "Inference"],
  ["rl-engineer", "Reinforcement learning"],
  ["research-engineer", "Research"],
  ["applied-ai", "Applied AI"],
  ["ml-engineer", "ML engineer"],
  ["backend-engineer", "Backend"],
  ["senior-engineer", "Senior engineer"],
] as const;

const results = ["connected", "cancelled", "taken", "expired", "failed"] as const;
type Notice = (typeof results)[number] | "disconnected" | "error" | "pathError";

/**
 * The API sends the browser back here with the result. A reload must not show it again, but
 * the section mounts twice on one page load: first for a guest, then for the account.
 */
let returned: Notice | undefined;
function readResult(): Notice | undefined {
  const url = new URL(location.href);
  const value = url.searchParams.get("discord");
  if (value !== null) {
    url.searchParams.delete("discord");
    history.replaceState(history.state, "", url);
    returned = results.find((name) => name === value);
  }
  return returned;
}

export function DiscordSettings({ userId }: { userId: string | undefined }) {
  const { t } = useMessages();
  const id = useId();
  const [connection, setConnection] = useState<ApiTypes["DiscordSettings"]>();
  const [notice, setNotice] = useState<Notice>();
  const [busy, setBusy] = useState(false);
  const pending = useRef(false);
  const mounted = useRef(true);

  const run = useCallback(
    async (work: (signal: AbortSignal) => Promise<void>, failure: Notice) => {
      if (!userId || pending.current) return;
      pending.current = true;
      setBusy(true);
      try {
        await work(AbortSignal.timeout(10_000));
      } catch {
        if (mounted.current && getPlayer()?.id === userId) setNotice(failure);
      } finally {
        pending.current = false;
        if (mounted.current) setBusy(false);
      }
    },
    [userId],
  );
  const read = useCallback(
    () =>
      run(async (signal) => {
        const current = result(await api.GET(endpoint, { signal, cache: "no-store" }));
        if (!mounted.current) return;
        setConnection(current);
        setNotice((shown) => (shown === "error" ? undefined : shown));
      }, "error"),
    [run],
  );
  useEffect(() => {
    mounted.current = true;
    const back = readResult();
    if (back) setNotice(back);
    void read();
    return () => {
      mounted.current = false;
    };
  }, [read]);

  const act = (work: (signal: AbortSignal) => Promise<void>, failure: Notice) => {
    returned = undefined;
    return run(work, failure);
  };
  const connect = () =>
    act(async (signal) => {
      const start = result(await api.POST(endpoint, { ...mutation, signal }));
      location.assign(start.url);
    }, "failed");
  const disconnect = () =>
    act(async (signal) => {
      result(await api.DELETE(endpoint, { ...mutation, signal }));
      setConnection((current) => current && { ...current, linked: false, path: null });
      setNotice("disconnected");
    }, "error");
  const choose = (path: string | null) =>
    act(async (signal) => {
      const before = connection?.path ?? null;
      setNotice(undefined);
      setConnection((current) => current && { ...current, path });
      try {
        result(await api.PATCH(endpoint, { ...mutation, body: { path }, signal }));
      } catch (error) {
        setConnection((current) => current && { ...current, path: before });
        throw error;
      }
    }, "pathError");

  const linked = connection?.linked === true;
  const about = connection?.available ? t("discord.about") : t("discord.guest");
  const wrong = notice && !["connected", "disconnected", "cancelled"].includes(notice);
  return (
    <section id="discord" className="settings-section" aria-labelledby="discord-title">
      <h2 id="discord-title">{t("discord.title")}</h2>
      <p className="settings-lead">{linked ? t("discord.linked") : about}</p>
      {linked && (
        <div className="setting-row setting-row-select">
          <span className="setting-text">
            <label className="setting-name" htmlFor={`${id}-path`}>
              {t("discord.path")}
            </label>
            <span className="setting-help" id={`${id}-help`}>
              {t("discord.pathHelp")}
            </span>
          </span>
          <select
            id={`${id}-path`}
            aria-describedby={`${id}-help`}
            value={connection?.path ?? ""}
            disabled={busy}
            onChange={(event) => void choose(event.target.value || null)}
          >
            <option value="">{t("discord.noPath")}</option>
            {paths.map(([value, name]) => (
              <option key={value} value={value} lang="en">
                {name}
              </option>
            ))}
          </select>
        </div>
      )}
      <p role={wrong ? "alert" : "status"} className="discord-notice">
        {notice && t(`discord.${notice}`)}
      </p>
      <div className="discord-actions">
        {notice === "error" ? (
          <button
            type="button"
            className="btn btn-text"
            disabled={busy}
            onClick={() => void read()}
          >
            {t("common.retry")}
          </button>
        ) : linked ? (
          <button
            type="button"
            className="btn btn-text"
            disabled={busy}
            onClick={() => void disconnect()}
          >
            {t("discord.unlink")}
          </button>
        ) : (
          connection?.available && (
            <button
              type="button"
              className="btn btn-text"
              disabled={busy}
              onClick={() => void connect()}
            >
              {t("discord.connect")}
            </button>
          )
        )}
        <a className="btn btn-text" rel="noreferrer" href={invite}>
          {t("discord.join")}
        </a>
      </div>
    </section>
  );
}
