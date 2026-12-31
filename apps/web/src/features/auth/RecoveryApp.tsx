import { useCallback, useEffect, useRef, useState } from "react";
import { type ApiTypes, api, errorText, mutation, result } from "../../lib/api";
import { copyText } from "../../lib/clipboard";
import { useMessages } from "../../lib/i18n";
import { dateText, withNodes } from "../../lib/i18n-rich";
import { finishSignIn, holdSignInCompletion } from "../../state/player";
import { CodeInput } from "./CodeInput";
import { Turnstile } from "./Turnstile";
import "./auth.css";
import "./recovery.css";

export default function RecoveryApp() {
  const { locale, t } = useMessages();
  const [email, setEmail] = useState(""),
    [code, setCode] = useState("");
  const [proof, setProof] = useState(""),
    [token, setToken] = useState("");
  const [finishCode, setFinishCode] = useState("");
  const [finishSent, setFinishSent] = useState(false);
  const [stage, setStage] = useState<"email" | "code" | "wait" | "done">("email");
  const [status, setStatus] = useState<ApiTypes["RecoveryStatus"]>();
  const [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [copied, setCopied] = useState(false);
  const inflight = useRef(false);
  const run = useCallback(async (action: () => Promise<void>) => {
    if (inflight.current) return;
    inflight.current = true;
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (error) {
      setError(errorText(error));
    } finally {
      inflight.current = false;
      setBusy(false);
    }
  }, []);
  const check = useCallback(async (value: string) => {
    setStatus(
      result(
        await api.POST("/v1/auth/recovery/status", { ...mutation, body: { recoveryToken: value } }),
      ),
    );
  }, []);
  useEffect(() => {
    const value = new URLSearchParams(location.hash.slice(1)).get("token");
    if (!value) return;
    setToken(value);
    setStage("wait");
    void run(() => check(value));
  }, [run, check]);
  return (
    <div className="recovery-form">
      {stage === "email" && <p>{t("recovery.intro")}</p>}
      {stage === "code" && <p>{t("auth.lead.code", { email })}</p>}
      {(stage === "email" || stage === "code") && (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void run(async () => {
              if (stage === "email") {
                result(
                  await api.POST("/v1/auth/recovery/start", {
                    ...mutation,
                    body: {
                      email,
                      locale: document.documentElement.lang || "en",
                      turnstile: proof,
                    },
                  }),
                );
                setStage("code");
              } else {
                const wait = result(
                  await api.POST("/v1/auth/recovery/verify", {
                    ...mutation,
                    body: { email, code },
                  }),
                );
                setToken(wait.recoveryToken);
                history.replaceState(
                  null,
                  "",
                  `${location.pathname}#token=${encodeURIComponent(wait.recoveryToken)}`,
                );
                setStatus({
                  state: "waiting",
                  eligibleAt: wait.eligibleAt,
                  expiresAt: wait.expiresAt,
                });
                setStage("wait");
              }
            });
          }}
        >
          {stage === "email" ? (
            <>
              <label>
                {t("auth.email")}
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
              <Turnstile onToken={setProof} />
            </>
          ) : (
            <CodeInput value={code} onChange={setCode} disabled={busy} />
          )}
          <button
            type="submit"
            className="btn btn-primary primary-action"
            disabled={busy || (stage === "email" ? !proof : code.length !== 6)}
          >
            {busy ? t("auth.wait") : stage === "email" ? t("auth.sendCode") : t("recovery.start")}
          </button>
        </form>
      )}
      {stage === "wait" &&
        (!status ? (
          <p role="status">{t("recovery.checking")}</p>
        ) : (
          <>
            <p role="status" aria-label={t("recovery.stateLabel")}>
              {status.state === "waiting"
                ? t("recovery.waiting")
                : status.state === "ready"
                  ? t("recovery.ready")
                  : status.state === "cancelled"
                    ? t("recovery.cancelled")
                    : status.state === "complete"
                      ? t("recovery.complete")
                      : t("recovery.expired")}
            </p>
            {(status.state === "waiting" || status.state === "ready") && (
              <>
                <p>
                  {withNodes(t("recovery.when"), {
                    eligible: (
                      <time dateTime={status.eligibleAt}>
                        {dateText(status.eligibleAt, locale)}
                      </time>
                    ),
                    expires: (
                      <time dateTime={status.expiresAt}>{dateText(status.expiresAt, locale)}</time>
                    ),
                  })}
                </p>
                <p>{t("recovery.saveLink")}</p>
                {status.state === "ready" &&
                  (finishSent ? (
                    <CodeInput value={finishCode} onChange={setFinishCode} disabled={busy} />
                  ) : (
                    <>
                      <p>{t("recovery.newCode")}</p>
                      <Turnstile onToken={setProof} />
                    </>
                  ))}
                <div className="security-actions">
                  <button
                    className="btn btn-secondary"
                    type="button"
                    disabled={busy}
                    onClick={() =>
                      void run(async () => {
                        await copyText(location.href);
                        setCopied(true);
                      })
                    }
                  >
                    {copied ? t("recovery.copied") : t("recovery.copy")}
                  </button>
                  <button
                    className="btn btn-secondary"
                    type="button"
                    disabled={busy}
                    onClick={() => void run(() => check(token))}
                  >
                    {t("recovery.check")}
                  </button>
                  <button
                    type="button"
                    className="btn btn-primary primary-action"
                    disabled={
                      busy ||
                      status.state !== "ready" ||
                      (finishSent ? finishCode.length !== 6 : !proof)
                    }
                    onClick={() =>
                      void run(async () => {
                        if (!finishSent) {
                          result(
                            await api.POST("/v1/auth/recovery/finish/start", {
                              ...mutation,
                              body: {
                                recoveryToken: token,
                                turnstile: proof,
                                locale: document.documentElement.lang || "en",
                              },
                            }),
                          );
                          setFinishCode("");
                          setFinishSent(true);
                          return;
                        }
                        await holdSignInCompletion();
                        const auth = result(
                          await api.POST("/v1/auth/recovery/finish", {
                            ...mutation,
                            body: { recoveryToken: token, code: finishCode },
                          }),
                        );
                        if (!auth.user) throw new Error("Missing recovery account");
                        await finishSignIn(auth.user, false);
                        history.replaceState(null, "", location.pathname);
                        setToken("");
                        setStage("done");
                      })
                    }
                  >
                    {finishSent ? t("recovery.finish") : t("recovery.sendFresh")}
                  </button>
                </div>
              </>
            )}
            {["cancelled", "expired"].includes(status.state) && (
              <a href="/recover">{t("recovery.again")}</a>
            )}
          </>
        ))}
      {stage === "done" && (
        <>
          <p role="status">{t("recovery.done")}</p>
          <a href="/settings#security">{t("recovery.setup")}</a>
        </>
      )}
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}

export function RecoveryCancel() {
  const { t } = useMessages();
  const [token, setToken] = useState(""),
    [done, setDone] = useState(false);
  const [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  useEffect(() => {
    const query = new URLSearchParams(location.search),
      value = query.get("recoveryCancel");
    if (!value) return;
    setToken(value);
    query.delete("recoveryCancel");
    history.replaceState(
      null,
      "",
      `${location.pathname}${query.size ? `?${query}` : ""}${location.hash}`,
    );
  }, []);
  if (!token && !done) return null;
  return (
    <section aria-labelledby="cancel-recovery-title">
      <h2 id="cancel-recovery-title">{t("recovery.cancel.title")}</h2>
      {done ? (
        <p role="status">{t("recovery.cancel.done")}</p>
      ) : (
        <>
          <p>{t("recovery.cancel.lead")}</p>
          <button
            className="btn btn-secondary"
            type="button"
            disabled={busy}
            onClick={async () => {
              setBusy(true);
              setError("");
              try {
                result(
                  await api.POST("/v1/auth/recovery/cancel", {
                    ...mutation,
                    body: { cancelToken: token },
                  }),
                );
                setDone(true);
                setToken("");
              } catch (error) {
                setError(errorText(error));
              } finally {
                setBusy(false);
              }
            }}
          >
            {t("recovery.cancel.button")}
          </button>
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
