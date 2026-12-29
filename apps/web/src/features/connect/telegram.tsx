import { useCallback, useEffect, useRef, useState } from "react";
import { type ApiTypes, api, mutation, result } from "../../lib/api";
import { useMessages } from "../../lib/i18n";
import { getPlayer } from "../../state/player";
import "./telegram.css";

const endpoint = "/v1/me/telegram";
const bot = "https://t.me/cogore_bot";

export function TelegramSettings({ userId }: { userId: string | undefined }) {
  const { t } = useMessages();
  const [connection, setConnection] = useState<ApiTypes["TelegramSettings"]>();
  const [token, setToken] = useState("");
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const [removed, setRemoved] = useState(false);
  const generation = useRef(0);
  const pending = useRef(false);
  const request = useCallback(
    async (action: "read" | "link" | "unlink") => {
      if (!userId || pending.current || getPlayer()?.id !== userId) return;
      const version = ++generation.current;
      const live = () => version === generation.current && getPlayer()?.id === userId;
      pending.current = true;
      setBusy(true);
      setFailed(false);
      const signal = AbortSignal.timeout(10000);
      try {
        if (action === "link") {
          const link = result(await api.POST(endpoint, { ...mutation, signal }));
          if (live()) {
            setToken(link.token);
            setRemoved(false);
          }
        } else if (action === "unlink") {
          result(await api.DELETE(endpoint, { ...mutation, signal }));
          if (live()) {
            setConnection((current) => current && { ...current, linked: false, hourUtc: null });
            setToken("");
            setRemoved(true);
          }
        } else {
          const current = result(await api.GET(endpoint, { signal, cache: "no-store" }));
          if (live()) {
            setConnection(current);
            if (current.linked || !current.available) setToken("");
            if (current.linked) setRemoved(false);
          }
        }
      } catch {
        if (live()) setFailed(true);
      } finally {
        if (live()) {
          pending.current = false;
          setBusy(false);
        }
      }
    },
    [userId],
  );
  useEffect(() => {
    void request("read");
    const check = () => void request("read");
    window.addEventListener("focus", check);
    window.addEventListener("online", check);
    return () => {
      generation.current++;
      pending.current = false;
      window.removeEventListener("focus", check);
      window.removeEventListener("online", check);
    };
  }, [request]);
  useEffect(() => {
    if (!token) return;
    const expiry = window.setTimeout(() => {
      setToken("");
      void request("read");
    }, 600000);
    return () => window.clearTimeout(expiry);
  }, [token, request]);
  const hour = connection?.hourUtc;
  const guest = !userId || (!connection?.available && !connection?.linked);
  const lead = guest
    ? t("telegram.guest")
    : connection?.linked
      ? hour == null
        ? t("telegram.linked")
        : t("telegram.scheduled", { hour: String(hour).padStart(2, "0") })
      : token
        ? t("telegram.link")
        : t("telegram.about");
  return (
    <section id="telegram" className="settings-section" aria-labelledby="telegram-title">
      <h2 id="telegram-title">{t("telegram.title")}</h2>
      <p className="settings-lead" role="status">
        {removed ? t("telegram.disconnected") : lead}
      </p>
      <div className="telegram-actions">
        {failed ? (
          <button
            type="button"
            className="btn btn-text"
            onClick={() => void request("read")}
            disabled={busy}
          >
            {t("common.retry")}
          </button>
        ) : guest ? (
          <a href={`${bot}?start=quiz`} rel="noreferrer" className="btn btn-text">
            {t("telegram.quiz")}
          </a>
        ) : connection?.linked ? (
          <button
            type="button"
            className="btn btn-text"
            disabled={busy}
            onClick={() => void request("unlink")}
          >
            {t("telegram.unlink")}
          </button>
        ) : token ? (
          <>
            <a
              className="btn btn-text"
              rel="noreferrer"
              target="_blank"
              href={`${bot}?start=link_${token}`}
            >
              {t("telegram.open")}
            </a>
            <button
              type="button"
              className="btn btn-text"
              onClick={() => void request("read")}
              disabled={busy}
            >
              {t("telegram.check")}
            </button>
          </>
        ) : (
          <button
            type="button"
            className="btn btn-text"
            disabled={busy}
            onClick={() => void request("link")}
          >
            {t("telegram.connect")}
          </button>
        )}
        {!token && (
          <a className="btn btn-text" rel="noreferrer" href="https://t.me/cogore">
            {t("telegram.channel")}
          </a>
        )}
      </div>
      {failed && <p role="alert">{t("telegram.error")}</p>}
    </section>
  );
}
