import { isNoticeGeneration } from "@cogore/api-client";
import { locales, localeTags, type Messages, message } from "@cogore/i18n";
import { useCallback, useEffect, useRef, useState } from "react";
import { type ApiTypes, api, errorText, mutation, result } from "../../lib/api";
import { type Settings, writeSettings } from "../../state/local";
import { getPlayer, setPlayer } from "../../state/player";
import { NoticeInbox, type NoticeLevels } from "./NoticeInbox";
import { noticeLanguage } from "./notice-language";

const catalogs = import.meta.glob<Messages>("../../../../../packages/i18n/messages/*.json", {
  import: "default",
});
const names = [
  "English",
  "Français",
  "Deutsch",
  "简体中文",
  "日本語",
  "Español",
  "Português",
  "한국어",
  "Italiano",
  "Русский",
  "Türkçe",
];

export function NotificationSettings({
  user,
  saved,
  levels,
}: {
  user: ApiTypes["User"];
  saved: (value: Settings) => void;
  levels: NoticeLevels;
}) {
  const [texts, setTexts] = useState<Partial<Messages>>({});
  const [textLanguage, setTextLanguage] = useState("en");
  const [busy, setBusy] = useState(false),
    [status, setStatus] = useState(false),
    [error, setError] = useState("");
  const [states, setStates] = useState<ApiTypes["NoticeState"][]>([]);
  const notice = states.find((item) => item.purpose === "dailyReminder");
  const [loading, setLoading] = useState(true);
  const generation = useRef(0);
  const sending = useRef(false);
  const accountId = user.id;
  const live = useCallback(
    (version: number) => generation.current === version && getPlayer()?.id === accountId,
    [accountId],
  );
  const refresh = useCallback(
    async (version: number) => {
      const values = result(
        await api.GET("/v1/me/notice-settings", { signal: AbortSignal.timeout(10_000) }),
      );
      const value = values.items.find((item) => item.purpose === "dailyReminder");
      if (
        !value ||
        ["dailyReminder", "friendRecordNotices", "friendDigest"].some(
          (purpose) =>
            !values.items.some(
              (item) => item.purpose === purpose && isNoticeGeneration(item.generation),
            ),
        )
      )
        throw new Error("The notice setting is not available.");
      if (!live(version)) return;
      setStates(values.items);
      const current = getPlayer();
      if (current)
        setPlayer({ ...current, prefs: { ...current.prefs, dailyReminder: value.enabled } });
    },
    [live],
  );
  const reload = useCallback(async () => {
    if (sending.current) return;
    const version = ++generation.current;
    setLoading(true);
    setError("");
    try {
      await refresh(version);
    } catch (cause) {
      if (live(version)) setError(errorText(cause));
    } finally {
      if (live(version)) setLoading(false);
    }
  }, [live, refresh]);
  useEffect(() => {
    void reload();
    return () => {
      generation.current++;
    };
    // The parent also keys this owner to the current account.
  }, [reload]);
  const [zones, setZones] = useState<string[]>([]);
  useEffect(() => {
    let cancelled = false;
    const locale = noticeLanguage(location.pathname, user.locale);
    setTexts({});
    setTextLanguage("en");
    void catalogs[`../../../../../packages/i18n/messages/${locale}.json`]?.()
      .then((value) => {
        if (!cancelled && getPlayer()?.id === accountId) {
          setTexts(value);
          setTextLanguage(localeTags[locale]);
        }
      })
      .catch(() => {}); // Keep the bundled English labels if the locale chunk is offline.
    setZones(Intl.supportedValuesOf("timeZone"));
    return () => {
      cancelled = true;
    };
  }, [accountId, user.locale]);
  const t = (key: keyof Messages) => message(key, texts);
  const zone = user.prefs.timezone ?? "";
  const choices = [...new Set([...(zone ? [zone] : []), "UTC", ...zones])].sort();
  async function save(
    prefs: {
      dailyReminder?: boolean;
      timezone?: string | null;
      friendRecordNotices?: boolean;
      friendRecordDigest?: boolean;
    },
    locale?: string,
  ) {
    if (sending.current || loading || getPlayer()?.id !== user.id) return;
    const previous = getPlayer();
    if (!previous) return;
    const version = ++generation.current;
    sending.current = true;
    setBusy(true);
    setStatus(false);
    setError("");
    setPlayer({
      ...previous,
      prefs: {
        ...previous.prefs,
        ...(prefs.dailyReminder === undefined ? {} : { dailyReminder: prefs.dailyReminder }),
        ...(prefs.timezone === undefined ? {} : { timezone: prefs.timezone }),
      },
      locale: locale ?? previous.locale,
    });
    try {
      let current: ApiTypes["User"];
      const purpose =
        prefs.dailyReminder === true
          ? "dailyReminder"
          : prefs.friendRecordNotices === true
            ? "friendRecordNotices"
            : prefs.friendRecordDigest === true
              ? "friendDigest"
              : undefined;
      if (purpose) {
        const selected = states.find((item) => item.purpose === purpose);
        if (!selected) throw new Error("Load the notice setting and try again.");
        const state = result(
          await api.POST("/v1/me/notices/{purpose}/enable", {
            ...mutation,
            signal: AbortSignal.timeout(10_000),
            params: { ...mutation.params, path: { purpose } },
            body: { expectedGeneration: selected.generation },
          }),
        );
        if (!live(version)) return;
        if (!isNoticeGeneration(state.generation))
          throw new Error("The notice setting is not available.");
        setStates((items) => items.map((item) => (item.purpose === purpose ? state : item)));
        current =
          purpose === "dailyReminder"
            ? { ...previous, prefs: { ...previous.prefs, dailyReminder: state.enabled } }
            : previous;
      } else {
        current = result(
          await api.PATCH("/v1/me", {
            ...mutation,
            signal: AbortSignal.timeout(10_000),
            body: { prefs, ...(locale ? { locale } : {}) },
          }),
        );
      }
      if (!live(version)) return;
      const settings = {
        prefs: current.prefs,
        locale: current.locale,
        updatedAt: new Date().toISOString(),
      };
      setPlayer(current);
      await writeSettings(settings);
      if (!live(version)) return;
      saved(settings);
      setStatus(true);
      await refresh(version);
    } catch (cause) {
      if (!live(version)) return;
      setPlayer(previous);
      setError(errorText(cause));
      // Reconcile uncertain delivery or a stale generation. Never repeat enable.
      try {
        await refresh(version);
      } catch {
        /* Keep the error and explicit retry. */
      }
    } finally {
      sending.current = false;
      if (live(version)) setBusy(false);
    }
  }
  return (
    <section id="notifications" aria-labelledby="notifications-title" lang={textLanguage}>
      <h2 id="notifications-title">{t("settings.notifications.title")}</h2>
      <fieldset disabled={busy || loading} aria-busy={busy || loading}>
        <label className="check-row">
          <input
            name="dailyReminder"
            type="checkbox"
            checked={user.prefs.dailyReminder}
            disabled={
              !notice || ((!user.emailVerified || !user.email) && !user.prefs.dailyReminder)
            }
            onChange={(event) => void save({ dailyReminder: event.target.checked })}
          />
          {t("settings.notifications.daily")}
        </label>
        <p className="setting-help">{t("settings.notifications.help")}</p>
        {notice?.idlePaused && <p>{t("settings.notifications.paused")}</p>}
        <label className="check-row">
          <input
            name="friendRecordNotices"
            type="checkbox"
            checked={
              states.find((item) => item.purpose === "friendRecordNotices")?.enabled ?? false
            }
            disabled={!states.some((item) => item.purpose === "friendRecordNotices")}
            onChange={(event) => void save({ friendRecordNotices: event.target.checked })}
          />
          {t("settings.notifications.friendRecords")}
        </label>
        <p className="setting-help">{t("settings.notifications.friendRecordsHelp")}</p>
        <label className="check-row">
          <input
            name="friendRecordDigest"
            type="checkbox"
            checked={states.find((item) => item.purpose === "friendDigest")?.enabled ?? false}
            disabled={
              !states.some((item) => item.purpose === "friendDigest") ||
              ((!user.emailVerified || !user.email) &&
                !states.find((item) => item.purpose === "friendDigest")?.enabled)
            }
            onChange={(event) => void save({ friendRecordDigest: event.target.checked })}
          />
          {t("settings.notifications.friendDigest")}
        </label>
        <p className="setting-help">{t("settings.notifications.friendDigestHelp")}</p>
        <p>
          {t(
            user.emailVerified && user.email
              ? "settings.notifications.address"
              : "settings.notifications.unverified",
          )}
        </p>
        {user.emailVerified && user.email && <p>{user.email}</p>}
        <label className="setting-field">
          {t("settings.notifications.timezone")}
          <select
            name="reminderTimezone"
            value={zone}
            onChange={(event) => void save({ timezone: event.target.value || null })}
          >
            <option value="">{t("settings.notifications.utc")}</option>
            {choices.map((value) => (
              <option key={value} value={value}>
                {value.replaceAll("_", " ")}
              </option>
            ))}
          </select>
        </label>
        <label className="setting-field">
          {t("settings.notifications.language")}
          <select
            name="reminderLanguage"
            value={user.locale}
            onChange={(event) => void save({}, event.target.value)}
          >
            {locales.map((value, index) => (
              <option key={value} value={value} lang={localeTags[value]}>
                {names[index]}
              </option>
            ))}
          </select>
        </label>
      </fieldset>
      <p role="status">
        {busy
          ? t("settings.notifications.saving")
          : status
            ? t("settings.notifications.saved")
            : ""}
      </p>
      {error && (
        <>
          <p role="alert">{error}</p>
          <button type="button" disabled={busy || loading} onClick={() => void reload()}>
            {t("common.retry")}
          </button>
        </>
      )}
      <NoticeInbox
        userId={user.id}
        refreshKey={states
          .map((item) => `${item.purpose}:${item.generation}:${item.enabled}`)
          .join("|")}
        texts={texts}
        levels={levels}
      />
    </section>
  );
}
