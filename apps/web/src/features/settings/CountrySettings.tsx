import { localeFromPath, type Messages, message } from "@cogore/i18n";
import { useEffect, useState } from "react";
import { type ApiTypes, api, errorText, mutation, result } from "../../lib/api";
import { getPlayer, setPlayer } from "../../state/player";

const catalogs = import.meta.glob<Messages>("../../../../../packages/i18n/messages/*.json", {
  import: "default",
});

export function CountrySettings({ user }: { user: ApiTypes["User"] }) {
  const [country, setCountry] = useState(user.country ?? "");
  const [texts, setTexts] = useState<Partial<Messages>>({});
  const [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [status, setStatus] = useState("");
  useEffect(() => setCountry(user.country ?? ""), [user.country]);
  useEffect(() => {
    let cancelled = false;
    const locale = localeFromPath(location.pathname);
    void catalogs[`../../../../../packages/i18n/messages/${locale}.json`]?.()
      .then((value) => {
        if (!cancelled) setTexts(value);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, []);
  const t = (key: keyof Messages) => message(key, texts);
  async function save() {
    setBusy(true);
    setError("");
    setStatus("");
    try {
      const current = result(
        await api.PATCH("/v1/me", {
          ...mutation,
          body: { country: country.trim().toUpperCase() || null },
        }),
      );
      if (getPlayer()?.id !== user.id) return;
      setPlayer(current);
      setCountry(current.country ?? "");
      setStatus(t("settings.country.saved"));
    } catch (cause) {
      setError(errorText(cause));
    } finally {
      setBusy(false);
    }
  }
  return (
    <form
      className="country-settings"
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <fieldset disabled={busy} aria-busy={busy}>
        <label className="setting-field">
          {t("settings.country.label")}
          <input
            name="country"
            type="text"
            autoComplete="country"
            autoCapitalize="characters"
            autoCorrect="off"
            spellCheck={false}
            enterKeyHint="done"
            maxLength={2}
            pattern="[A-Za-z]{2}"
            aria-describedby="country-help"
            value={country}
            onChange={(event) => setCountry(event.target.value)}
          />
        </label>
        <p className="setting-help" id="country-help">
          {t("settings.country.help")}
        </p>
        <button type="submit">{t("settings.country.save")}</button>
      </fieldset>
      {error && <p role="alert">{error}</p>}
      <p role="status">{status}</p>
    </form>
  );
}
