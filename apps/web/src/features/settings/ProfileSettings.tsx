import { useEffect, useId, useState } from "react";
import { type ApiTypes, api, errorText, mutation, result } from "../../lib/api";
import { getPlayer, setPlayer } from "../../state/player";
import { usePrivacyWords } from "./privacy-words";

/** Correct the handle and the display name. A changed name waits for a review. */
export function ProfileSettings({ user }: { user: ApiTypes["User"] }) {
  const t = usePrivacyWords();
  const id = useId();
  const [handle, setHandle] = useState(user.handle),
    [name, setName] = useState(user.displayName);
  const [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [status, setStatus] = useState("");
  useEffect(() => setHandle(user.handle), [user.handle]);
  useEffect(() => setName(user.displayName), [user.displayName]);
  const changed = handle.trim() !== user.handle || name.trim() !== user.displayName;
  async function save() {
    setBusy(true);
    setError("");
    setStatus("");
    try {
      const body: { handle?: string; displayName?: string } = {};
      if (handle.trim() !== user.handle) body.handle = handle.trim();
      if (name.trim() !== user.displayName) body.displayName = name.trim();
      const response = await api.PATCH("/v1/me", { ...mutation, body });
      const code = (response.error as ApiTypes["Problem"] | undefined)?.code;
      if (code === "moderation.review_required") {
        setStatus(t("settings.privacy.profileReview"));
        return;
      }
      if (code === "moderation.rejected") {
        setError(t("settings.privacy.profileRejected"));
        return;
      }
      const current = result(response);
      if (getPlayer()?.id !== user.id) return;
      setPlayer(current);
      setStatus(t("settings.privacy.profileSaved"));
    } catch (cause) {
      setError(errorText(cause));
    } finally {
      setBusy(false);
    }
  }
  return (
    <form
      className="profile-settings"
      aria-labelledby={`${id}-title`}
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <h3 id={`${id}-title`}>{t("settings.privacy.profile")}</h3>
      <fieldset className="profile-fields" disabled={busy} aria-busy={busy}>
        <label className="setting-field">
          {t("settings.privacy.handle")}
          <input
            name="handle"
            type="text"
            autoComplete="username"
            autoCapitalize="none"
            autoCorrect="off"
            spellCheck={false}
            enterKeyHint="done"
            minLength={3}
            maxLength={24}
            pattern="[a-z0-9][a-z0-9\-]{1,22}[a-z0-9]"
            required
            aria-describedby={`${id}-handle`}
            value={handle}
            onChange={(event) => setHandle(event.target.value.toLowerCase())}
          />
        </label>
        <p className="setting-help" id={`${id}-handle`}>
          {t("settings.privacy.handleHelp")}
        </p>
        <label className="setting-field">
          {t("settings.privacy.displayName")}
          <input
            name="displayName"
            type="text"
            autoComplete="nickname"
            enterKeyHint="done"
            maxLength={40}
            aria-describedby={`${id}-name`}
            value={name}
            onChange={(event) => setName(event.target.value)}
          />
        </label>
        <p className="setting-help" id={`${id}-name`}>
          {t("settings.privacy.displayNameHelp")}
        </p>
        <p className="setting-help">{t("settings.privacy.emailHint")}</p>
        <button type="submit" disabled={!changed}>
          {t("settings.privacy.saveProfile")}
        </button>
      </fieldset>
      {error && <p role="alert">{error}</p>}
      <p role="status">{status}</p>
    </form>
  );
}
