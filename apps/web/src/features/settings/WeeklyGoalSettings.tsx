import { useCallback, useEffect, useId, useRef, useState } from "react";
import { api, errorText, mutation, result } from "../../lib/api";
import { useMessages } from "../../lib/i18n";
import { getPlayer } from "../../state/player";

type Choice = "off" | "3" | "5";
const choiceOf = (days: number | null | undefined): Choice =>
  days === 3 ? "3" : days === 5 ? "5" : "off";

/**
 * RET-18: the weekly goal, off by default. It is private: no public page shows it.
 * This section is mounted with the current account ID as its React key.
 */
export function WeeklyGoalSettings({
  userId,
  saved,
}: {
  userId: string;
  saved: (text: string) => void;
}) {
  const { t } = useMessages();
  const id = useId();
  const [choice, setChoice] = useState<Choice>("off");
  const [loading, setLoading] = useState(true),
    [loaded, setLoaded] = useState(false),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const generation = useRef(0);
  const live = useCallback(
    (version: number) => generation.current === version && getPlayer()?.id === userId,
    [userId],
  );
  const load = useCallback(async () => {
    const version = ++generation.current;
    setLoading(true);
    setError("");
    try {
      const found = result(
        await api.GET("/v1/me/weekly-goal", {
          cache: "no-store",
          signal: AbortSignal.timeout(10_000),
        }),
      );
      if (live(version)) {
        setChoice(choiceOf(found.days));
        setLoaded(true);
      }
    } catch (cause) {
      if (live(version)) setError(errorText(cause));
    } finally {
      if (live(version)) setLoading(false);
    }
  }, [live]);
  useEffect(() => {
    void load();
    return () => {
      generation.current++;
    };
  }, [load]);
  async function change(value: Choice) {
    if (busy || loading || !loaded || getPlayer()?.id !== userId) return;
    const previous = choice;
    const version = ++generation.current;
    setChoice(value);
    setBusy(true);
    setError("");
    try {
      const found = result(
        await api.PUT("/v1/me/weekly-goal", {
          ...mutation,
          body: { days: value === "off" ? null : Number(value) },
          signal: AbortSignal.timeout(10_000),
        }),
      );
      if (!live(version)) return;
      setChoice(choiceOf(found.days));
      saved(t("weeklyGoal.saved"));
    } catch (cause) {
      if (live(version)) {
        setChoice(previous);
        setError(errorText(cause));
      }
    } finally {
      if (live(version)) setBusy(false);
    }
  }
  return (
    <section
      id="weekly-goal"
      className="settings-section weekly-goal-settings"
      aria-labelledby="weekly-goal-title"
      aria-busy={loading || busy}
    >
      <h2 id="weekly-goal-title">{t("weeklyGoal.title")}</h2>
      <div className="setting-row setting-row-select">
        <span className="setting-text">
          <label className="setting-name" htmlFor={`${id}-days`}>
            {t("weeklyGoal.label")}
          </label>
          <span className="setting-help" id={`${id}-help`}>
            {t("weeklyGoal.help")}
          </span>
        </span>
        <select
          id={`${id}-days`}
          aria-describedby={`${id}-help`}
          value={choice}
          disabled={!loaded}
          onChange={(event) => void change(event.target.value as Choice)}
        >
          <option value="off">{t("weeklyGoal.off")}</option>
          <option value="3">{t("weeklyGoal.three")}</option>
          <option value="5">{t("weeklyGoal.five")}</option>
        </select>
      </div>
      {loading && !error && <p role="status">{t("weeklyGoal.loading")}</p>}
      {error && (
        <div role="alert">
          <p>{error}</p>
          {!loaded && !loading && (
            <button type="button" onClick={() => void load()}>
              {t("weeklyGoal.retry")}
            </button>
          )}
        </div>
      )}
    </section>
  );
}
