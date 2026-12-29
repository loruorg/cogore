import { message } from "@cogore/i18n";
import { useEffect, useId, useState } from "react";
import { type ApiTypes, api, errorText, mutation, result } from "../../lib/api";
import { setPlayer } from "../../state/player";
import { browserGpc, usePrivacyWords } from "./privacy-words";
import { StepUp } from "./SecuritySheet";
import { SwitchRow } from "./SwitchRow";

type Visibility = "publicProfile" | "showOnLeaderboards";

/**
 * Visibility, email choices, export and deletion. Every public choice starts
 * off. Export and deletion need a fresh sign-in proof (step-up).
 */
export function PrivacySettings({
  user,
  duelMatchmaking,
  setDuelMatchmaking,
  saved,
}: {
  user: ApiTypes["User"];
  duelMatchmaking: boolean;
  setDuelMatchmaking: (value: boolean) => void;
  saved: (text: string) => void;
}) {
  const t = usePrivacyWords();
  const id = useId();
  const [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const [gpc, setGpc] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [download, setDownload] = useState("");
  const [proof, setProof] = useState<{ action: () => Promise<void>; destructive: boolean }>();
  useEffect(() => {
    if (browserGpc()) {
      setGpc(true);
      return;
    }
    // Some browsers send the header only. The API reads it and stores nothing.
    let current = true;
    void api
      .GET("/v1/me")
      .then(({ response }) => {
        if (current && response.headers.get("cogore-gpc") === "1") setGpc(true);
      })
      .catch(() => {});
    return () => {
      current = false;
    };
  }, []);
  async function visibility(field: Visibility, checked: boolean) {
    setBusy(true);
    setError("");
    setPlayer({ ...user, [field]: checked });
    try {
      setPlayer(result(await api.PATCH("/v1/me", { ...mutation, body: { [field]: checked } })));
      saved(t("settings.privacy.saved"));
    } catch (cause) {
      setPlayer(user);
      setError(errorText(cause));
    } finally {
      setBusy(false);
    }
  }
  const deletion = user.deletionScheduledAt ? new Date(user.deletionScheduledAt) : undefined;
  return (
    <section id="privacy" className="settings-section" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`}>{t("settings.privacy.title")}</h2>
      <p className="settings-lead">{t("settings.privacy.lead")}</p>
      {gpc && (
        <p className="privacy-signal" data-testid="gpc-line">
          {t("settings.privacy.gpc")}
        </p>
      )}
      <h3 className="privacy-heading">{t("settings.privacy.visibility")}</h3>
      <SwitchRow
        label={t("settings.privacy.publicProfile")}
        help={t("settings.privacy.publicProfileHelp")}
        checked={user.publicProfile}
        disabled={busy}
        onChange={(checked) => void visibility("publicProfile", checked)}
      />
      {user.publicProfile && (
        <a className="settings-link" href={`/u/${encodeURIComponent(user.handle)}`}>
          {message("profile.title")}
        </a>
      )}
      <SwitchRow
        label={t("settings.privacy.leaderboards")}
        help={t("settings.privacy.leaderboardsHelp")}
        checked={user.showOnLeaderboards}
        disabled={busy}
        onChange={(checked) => void visibility("showOnLeaderboards", checked)}
      />
      <SwitchRow
        label={t("settings.privacy.duels")}
        help={t("settings.privacy.duelsHelp")}
        checked={duelMatchmaking}
        disabled={busy}
        onChange={setDuelMatchmaking}
      />
      <h3 className="privacy-heading">{t("settings.privacy.email")}</h3>
      <p className="setting-help">{t("settings.privacy.emailHelp")}</p>
      <a className="settings-link" href="#notifications">
        {t("settings.privacy.emailLink")}
      </a>
      <h3 className="privacy-heading">{t("settings.privacy.data")}</h3>
      <div className="privacy-action">
        <p className="setting-help">{t("settings.privacy.exportHelp")}</p>
        <button
          type="button"
          disabled={busy}
          onClick={() => {
            setError("");
            setDownload("");
            setProof({
              destructive: false,
              action: async () => {
                setDownload(result(await api.GET("/v1/me/export")).url);
              },
            });
          }}
        >
          {t("settings.privacy.export")}
        </button>
        {download && (
          <p role="status">
            {t("settings.privacy.exportReady")}{" "}
            <a href={download} download="cogore-export.json" rel="noreferrer">
              {t("settings.privacy.download")}
            </a>
          </p>
        )}
      </div>
      <div className="privacy-action">
        {deletion ? (
          <p role="status" className="privacy-deletion">
            {t("settings.privacy.deleteScheduled", {
              date: deletion.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" }),
            })}
          </p>
        ) : (
          <>
            <p className="setting-help">{t("settings.privacy.deleteHelp")}</p>
            {confirmDelete ? (
              <fieldset className="privacy-confirm">
                <legend>{t("settings.privacy.deleteConfirm")}</legend>
                <div className="security-actions">
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() =>
                      setProof({
                        destructive: true,
                        action: async () => {
                          const value = result(await api.DELETE("/v1/me", mutation));
                          setPlayer({ ...user, deletionScheduledAt: value.deleteAt });
                          setConfirmDelete(false);
                        },
                      })
                    }
                  >
                    {t("settings.privacy.deleteYes")}
                  </button>
                  <button type="button" disabled={busy} onClick={() => setConfirmDelete(false)}>
                    {t("settings.privacy.deleteNo")}
                  </button>
                </div>
              </fieldset>
            ) : (
              <button type="button" disabled={busy} onClick={() => setConfirmDelete(true)}>
                {t("settings.privacy.delete")}
              </button>
            )}
          </>
        )}
      </div>
      {error && <p role="alert">{error}</p>}
      <a className="settings-link" href="/privacy">
        {t("settings.privacy.notice")}
      </a>
      {proof && <StepUp user={user} {...proof} close={() => setProof(undefined)} />}
    </section>
  );
}
