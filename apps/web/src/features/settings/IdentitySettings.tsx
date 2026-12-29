import { useCallback, useEffect, useState } from "react";
import { type ApiTypes, api, apiOrigin, errorText, mutation, result } from "../../lib/api";
import { useMessages } from "../../lib/i18n";
import { loadPlayer } from "../../state/player";
import { CodeInput } from "../auth/CodeInput";
import { GithubMark } from "../auth/GithubMark";
import { useSignInMethods } from "../auth/methods";
import { githubRow } from "./github-row";
import { Sheet, StepUp } from "./SecuritySheet";

export function IdentitySettings({ user }: { user: ApiTypes["User"] }) {
  const { t } = useMessages();
  const [identities, setIdentities] = useState<ApiTypes["Identity"][]>([]);
  const [proof, setProof] = useState<() => Promise<void>>();
  const [changeEmail, setChangeEmail] = useState(false),
    [email, setEmail] = useState(""),
    [code, setCode] = useState(""),
    [sent, setSent] = useState(false),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [status, setStatus] = useState("");
  const refresh = useCallback(async () => {
    setIdentities(result(await api.GET("/v1/me/identities")).items);
  }, []);
  useEffect(() => {
    void refresh().catch((error) => setError(errorText(error)));
  }, [refresh]);
  const github = identities.find((identity) => identity.provider === "github");
  const githubAction = githubRow(Boolean(github), useSignInMethods());
  async function submit() {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      if (sent) {
        result(
          await api.POST("/v1/me/email/change/verify", { ...mutation, body: { email, code } }),
        );
        await loadPlayer();
        await refresh();
        setChangeEmail(false);
        setStatus(t("settings.identity.emailSaved"));
      } else {
        result(await api.POST("/v1/me/email/change/start", { ...mutation, body: { email } }));
        setSent(true);
      }
    } catch (error) {
      setError(errorText(error));
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="identity-settings">
      <h3>{t("auth.email")}</h3>
      <p>{user.email || t("settings.identity.noEmail")}</p>
      <button
        type="button"
        onClick={() => {
          setError("");
          setStatus("");
          setProof(() => async () => {
            setEmail("");
            setCode("");
            setSent(false);
            setChangeEmail(true);
          });
        }}
      >
        {user.email ? t("auth.changeEmail") : t("settings.identity.addEmail")}
      </button>
      {githubAction && (
        <>
          <h3>{t("settings.identity.github")}</h3>
          <p>
            {github
              ? github.providerLogin
                ? t("settings.identity.githubConnected", { name: github.providerLogin })
                : t("settings.identity.githubFallback")
              : t("settings.identity.githubNone")}
          </p>
          <button
            type="button"
            onClick={() => {
              setError("");
              setStatus("");
              setProof(() => async () => {
                if (github) {
                  result(await api.DELETE("/v1/me/identities/github", mutation));
                  await refresh();
                  setStatus(t("settings.identity.githubGone"));
                } else {
                  location.assign(
                    `${apiOrigin}/v1/me/identities/github/start?return_to=%2Fsettings`,
                  );
                }
              });
            }}
          >
            {githubAction === "connect" && <GithubMark />}
            {githubAction === "disconnect"
              ? t("settings.identity.githubDisconnect")
              : t("settings.identity.githubConnect")}
          </button>
        </>
      )}
      <p role="status" aria-label={t("settings.identity.status")}>
        {status}
      </p>
      {error && !changeEmail && <p role="alert">{error}</p>}
      {proof && (
        <StepUp user={user} action={proof} destructive={false} close={() => setProof(undefined)} />
      )}
      {changeEmail && (
        <Sheet
          title={user.email ? t("auth.changeEmail") : t("settings.identity.addEmail")}
          close={() => setChangeEmail(false)}
        >
          <p>{sent ? t("auth.lead.code", { email }) : t("settings.identity.newEmailLead")}</p>
          <form
            onSubmit={(event) => {
              event.preventDefault();
              void submit();
            }}
          >
            {sent ? (
              <CodeInput value={code} onChange={setCode} disabled={busy} />
            ) : (
              <label>
                {t("settings.identity.newEmail")}
                <input
                  type="email"
                  autoComplete="email"
                  autoCapitalize="none"
                  autoCorrect="off"
                  spellCheck={false}
                  enterKeyHint="send"
                  required
                  maxLength={254}
                  value={email}
                  onChange={(event) => setEmail(event.target.value)}
                  disabled={busy}
                />
              </label>
            )}
            <button
              type="submit"
              className="primary-action"
              disabled={busy || (sent && code.length !== 6)}
            >
              {busy ? t("auth.wait") : sent ? t("settings.identity.saveEmail") : t("auth.sendCode")}
            </button>
            {error && <p role="alert">{error}</p>}
          </form>
        </Sheet>
      )}
    </div>
  );
}
