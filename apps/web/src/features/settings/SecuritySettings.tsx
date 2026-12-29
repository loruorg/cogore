import { useCallback, useEffect, useState } from "react";
import { type ApiTypes, api, errorText, mutation, result } from "../../lib/api";
import { useMessages } from "../../lib/i18n";
import { dateText } from "../../lib/i18n-rich";
import { loadPlayer, setPlayer } from "../../state/player";
import { CodeInput } from "../auth/CodeInput";
import { createPasskey } from "../auth/passkeys";
import { RecoveryNotice } from "../auth/RecoveryNotice";
import { IdentitySettings } from "./IdentitySettings";
import { Sheet, StepUp } from "./SecuritySheet";
import { eventLabel } from "./security-events";

export function SecuritySettings({ user }: { user: ApiTypes["User"] }) {
  const { locale, t } = useMessages();
  const [sessions, setSessions] = useState<ApiTypes["Session"][]>([]),
    [events, setEvents] = useState<ApiTypes["SecurityEvent"][]>([]),
    [keys, setKeys] = useState<ApiTypes["Passkey"][]>([]);
  const [setup, setSetup] = useState<ApiTypes["TotpSetup"]>(),
    [codes, setCodes] = useState<string[]>(),
    [code, setCode] = useState("");
  const [proof, setProof] = useState<{ action: () => Promise<void>; destructive: boolean }>();
  const [error, setError] = useState(""),
    [status, setStatus] = useState(""),
    [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(true);
  const [keyName, setKeyName] = useState("");
  const refresh = useCallback(async () => {
    const values = await Promise.all([
      api.GET("/v1/me/sessions"),
      api.GET("/v1/me/security-events"),
      api.GET("/v1/me/passkeys"),
    ]);
    setSessions(result(values[0]).items);
    setEvents(result(values[1]).items);
    setKeys(result(values[2]).items);
  }, []);
  useEffect(() => {
    void refresh()
      .catch((error) => setError(errorText(error)))
      .finally(() => setLoading(false));
  }, [refresh]);
  async function run(action: () => Promise<void>) {
    setBusy(true);
    setError("");
    setStatus("");
    try {
      await action();
    } catch (error) {
      setError(errorText(error));
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <RecoveryNotice />
      <section id="security" aria-labelledby="security-title">
        <h2 id="security-title">{t("settings.security.title")}</h2>
        <IdentitySettings user={user} />
        <h3>{t("settings.security.authenticator")}</h3>
        <p>{user.mfaEnabled ? t("settings.security.on") : t("settings.security.off")}</p>
        <div className="security-actions">
          {user.mfaEnabled ? (
            <>
              <button
                type="button"
                disabled={busy || loading}
                onClick={() =>
                  setProof({
                    destructive: false,
                    action: async () => {
                      result(await api.DELETE("/v1/me/totp", mutation));
                      await loadPlayer();
                      await refresh();
                      setStatus(t("settings.security.removed"));
                    },
                  })
                }
              >
                {t("settings.security.remove")}
              </button>
              <button
                type="button"
                disabled={busy || loading}
                onClick={() =>
                  setProof({
                    destructive: false,
                    action: async () => {
                      setCodes(
                        result(await api.POST("/v1/me/recovery-codes/regenerate", mutation)).codes,
                      );
                    },
                  })
                }
              >
                {t("settings.security.newCodes")}
              </button>
            </>
          ) : (
            <button
              type="button"
              disabled={busy || loading}
              onClick={() =>
                setProof({
                  destructive: false,
                  action: async () => {
                    setSetup(result(await api.POST("/v1/me/totp/setup", mutation)));
                    setCode("");
                  },
                })
              }
            >
              {t("settings.security.add")}
            </button>
          )}
        </div>
        <h3>{t("settings.security.passkeys")}</h3>
        <p>{t("settings.security.passkeysLead")}</p>
        <label className="setting-field">
          {t("settings.security.passkeyName")}
          <input
            value={keyName}
            onChange={(event) => setKeyName(event.target.value)}
            maxLength={80}
            autoComplete="off"
            enterKeyHint="done"
            placeholder={t("settings.device.title")}
          />
        </label>
        <button
          type="button"
          disabled={busy || loading}
          onClick={() =>
            setProof({
              destructive: false,
              action: async () => {
                const challenge = result(
                  await api.POST("/v1/me/passkeys/register/start", {
                    ...mutation,
                    body: { name: keyName || t("settings.device.title") },
                  }),
                );
                const registered = result(
                  await api.POST("/v1/me/passkeys/register/finish", {
                    ...mutation,
                    body: await createPasskey(challenge),
                  }),
                );
                await loadPlayer();
                await refresh();
                if (registered.recoveryCodes) setCodes(registered.recoveryCodes);
                setStatus(t("settings.security.passkeyAdded", { name: registered.passkey.name }));
              },
            })
          }
        >
          {t("settings.security.addPasskey")}
        </button>
        <ul className="security-list">
          {keys.map((key) => (
            <li key={key.id}>
              <span>{key.name}</span>
              <button
                type="button"
                aria-label={t("settings.security.removeNamed", { name: key.name })}
                disabled={busy || loading}
                onClick={() =>
                  setProof({
                    destructive: false,
                    action: async () => {
                      result(
                        await api.DELETE("/v1/me/passkeys/{id}", {
                          params: { ...mutation.params, path: { id: key.id } },
                        }),
                      );
                      await refresh();
                      await loadPlayer();
                      setStatus(t("settings.security.passkeyRemoved"));
                    },
                  })
                }
              >
                {t("settings.security.removeShort")}
              </button>
            </li>
          ))}
        </ul>
        <h3>{t("settings.security.sessions")}</h3>
        <ul className="security-list">
          {sessions.map((session) => (
            <li key={session.id}>
              <div>
                <p>
                  {session.deviceLabel || t("settings.security.browser")}
                  {session.current ? ` · ${t("settings.security.thisSession")}` : ""}
                </p>
                <small>
                  {t("settings.security.lastUsed", { time: dateText(session.lastSeenAt, locale) })}
                  {session.country ? ` · ${session.country}` : ""}
                </small>
              </div>
              <button
                type="button"
                aria-label={
                  session.current
                    ? t("settings.security.signOutHere")
                    : t("settings.security.signOutNamed", { name: session.deviceLabel })
                }
                disabled={busy || loading}
                onClick={() =>
                  void run(async () => {
                    result(
                      await api.DELETE("/v1/me/sessions/{id}", {
                        params: { ...mutation.params, path: { id: session.id } },
                      }),
                    );
                    if (session.current) setPlayer(null);
                    else await refresh();
                  })
                }
              >
                {t("auth.signOut")}
              </button>
            </li>
          ))}
        </ul>
        <button
          type="button"
          disabled={busy || loading}
          onClick={() =>
            void run(async () => {
              result(await api.POST("/v1/auth/logout-all", mutation));
              setPlayer(null);
            })
          }
        >
          {t("settings.security.signOutAll")}
        </button>
        <h3>{t("settings.security.activity")}</h3>
        <ul className="security-list">
          {events.slice(0, 10).map((event) => (
            <li key={event.id}>
              <span>{eventLabel(event.kind, t)}</span>
              <small>{dateText(event.createdAt, locale)}</small>
            </li>
          ))}
        </ul>
        <p className="setting-help">{t("settings.security.recoveryHelp")}</p>
        <p role="status" aria-label={t("settings.security.status")}>
          {status}
        </p>
        {error && <p role="alert">{error}</p>}
      </section>
      {proof && <StepUp user={user} {...proof} close={() => setProof(undefined)} />}
      {(setup || codes) && (
        <Sheet
          title={codes ? t("auth.codes.title") : t("settings.security.add")}
          close={() => {
            setSetup(undefined);
            setCodes(undefined);
            setCode("");
          }}
        >
          {codes ? (
            <>
              <p>{t("settings.security.codesLead")}</p>
              <ul className="recovery-codes">
                {codes.map((value) => (
                  <li key={value}>{value}</li>
                ))}
              </ul>
              <button
                type="button"
                onClick={() => {
                  const blob = new Blob([codes.join("\n")], { type: "text/plain" });
                  const url = URL.createObjectURL(blob),
                    link = document.createElement("a");
                  link.href = url;
                  link.download = "cogore-recovery-codes.txt";
                  link.click();
                  setTimeout(() => URL.revokeObjectURL(url), 1000);
                }}
              >
                {t("auth.codes.save")}
              </button>
            </>
          ) : (
            setup && (
              <>
                <p>{t("settings.security.scan")}</p>
                <img
                  className="security-qr"
                  src={`data:image/svg+xml,${encodeURIComponent(setup.qrSvg)}`}
                  alt={t("settings.security.qrAlt")}
                />
                <p className="security-code" data-testid="authenticator-secret">
                  {setup.secret}
                </p>
                <form
                  onSubmit={(event) => {
                    event.preventDefault();
                    void run(async () => {
                      const created = result(
                        await api.POST("/v1/me/totp/confirm", { ...mutation, body: { code } }),
                      ).codes;
                      setCodes(created.length ? created : undefined);
                      setSetup(undefined);
                      await loadPlayer();
                      await refresh();
                    });
                  }}
                >
                  <CodeInput value={code} onChange={setCode} disabled={busy || loading} />
                  <button
                    type="submit"
                    className="primary-action"
                    disabled={busy || code.length !== 6}
                  >
                    {t("common.confirm")}
                  </button>
                  {error && <p role="alert">{error}</p>}
                </form>
              </>
            )
          )}
        </Sheet>
      )}
    </>
  );
}
