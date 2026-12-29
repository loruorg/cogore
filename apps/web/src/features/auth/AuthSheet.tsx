import { useEffect, useRef, useState } from "react";
import { type ApiTypes, api, errorText, mutation, result } from "../../lib/api";
import { useMessages } from "../../lib/i18n";
import { hasGuestProgressToChoose } from "../../state/challenge-identity";
import { finishSignIn, holdSignInCompletion } from "../../state/player";
import { AgeCheck, ageRequired } from "./AgeCheck";
import { CodeInput } from "./CodeInput";
import { GithubMark } from "./GithubMark";
import { currentPage, githubStart } from "./github";
import { useSignInMethods } from "./methods";
import { ProgressChoice } from "./ProgressChoice";
import { createPasskey, getPasskey, passkeyLogin } from "./passkeys";
import { Turnstile } from "./Turnstile";
import "./auth.css";

export function AuthSheet({ close, pendingToken }: { close: () => void; pendingToken?: string }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [email, setEmail] = useState(""),
    [code, setCode] = useState(""),
    [token, setToken] = useState("");
  const [stage, setStage] = useState<
    "email" | "code" | "age" | "mfa" | "passkey" | "passkey-create"
  >(pendingToken ? "mfa" : "email");
  const { t } = useMessages();
  // The sign-up answer "I am 16 or older". Only a new account needs it.
  const [adult, setAdult] = useState(false);
  const [pending, setPending] = useState(pendingToken ?? ""),
    [method, setMethod] = useState<"totp" | "recovery">("totp");
  const [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const [cooldown, setCooldown] = useState(0),
    [sentEmail, setSentEmail] = useState(""),
    [challengeVersion, setChallengeVersion] = useState(0);
  const inflight = useRef(false);
  const [recoveryCodes, setRecoveryCodes] = useState<string[]>();
  const [signedIn, setSignedIn] = useState<ApiTypes["AuthResult"]>();
  const [emailStarted, setEmailStarted] = useState(false);
  // GitHub sign-in is optional. Show it only when the API says it is on.
  const methods = useSignInMethods();
  const github = methods?.github === true;
  useEffect(() => {
    const node = dialog.current,
      active = document.activeElement;
    node?.showModal();
    return () => {
      node?.close();
      if (active instanceof HTMLElement) active.focus();
    };
  }, []);
  useEffect(() => {
    if (cooldown <= 0) return;
    const id = window.setTimeout(() => setCooldown((value) => value - 1), 1000);
    return () => clearTimeout(id);
  }, [cooldown]);
  async function run(action: () => Promise<void>) {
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
  }
  async function complete(value: ApiTypes["AuthResult"]) {
    if (value.needs2fa && value.pendingToken) {
      setPending(value.pendingToken);
      setStage("mfa");
      setCode("");
    } else if (value.user) {
      await holdSignInCompletion();
      if (await hasGuestProgressToChoose()) setSignedIn(value);
      else await finish(value, true);
    }
  }
  async function finish(value: ApiTypes["AuthResult"], keep: boolean) {
    if (!value.user) throw new Error("Sign-in did not return an account.");
    await finishSignIn(value.user, keep);
    setSignedIn(undefined);
    if (value.recoveryCodes?.length) setRecoveryCodes(value.recoveryCodes);
    else close();
  }
  function send() {
    if (cooldown > 0 && email.trim().toLowerCase() === sentEmail) return;
    void run(async () => {
      result(
        await api.POST("/v1/auth/email/start", {
          ...mutation,
          body: { email, locale: document.documentElement.lang || "en", turnstile: token },
        }),
      );
      setStage("code");
      setCode("");
      setCooldown(30);
      setSentEmail(email.trim().toLowerCase());
      setToken("");
      setChallengeVersion((value) => value + 1);
    });
  }
  function verify(value: string) {
    void run(async () => {
      await holdSignInCompletion();
      if (stage === "code" || stage === "age") {
        const response = await api.POST("/v1/auth/email/verify", {
          ...mutation,
          body: { email, code: value, ...(stage === "age" ? { ageConfirmed: adult } : {}) },
        });
        // A new account needs the age answer. The same code stays valid.
        if (ageRequired(response)) {
          setAdult(false);
          setStage("age");
          return;
        }
        await complete(result(response));
        return;
      }
      await complete(
        result(
          await api.POST("/v1/auth/2fa/verify", {
            ...mutation,
            body: { pendingToken: pending, method, code: value },
          }),
        ),
      );
    });
  }
  function changeCode(value: string) {
    setCode(value);
    if (value.length === 6 && (stage === "code" || method === "totp")) verify(value);
  }
  if (signedIn)
    return (
      <dialog
        ref={dialog}
        className="auth-sheet"
        aria-labelledby="claim-progress-title"
        onCancel={(event) => {
          event.preventDefault();
          void run(() => finish(signedIn, true));
        }}
      >
        <ProgressChoice
          busy={busy}
          error={error}
          choose={(keep) => void run(() => finish(signedIn, keep))}
        />
      </dialog>
    );
  if (recoveryCodes)
    return (
      <dialog
        ref={dialog}
        className="auth-sheet"
        aria-labelledby="recovery-codes-title"
        onCancel={(event) => {
          event.preventDefault();
          close();
        }}
      >
        <h2 id="recovery-codes-title">{t("auth.codes.title")}</h2>
        <p>{t("auth.codes.lead")}</p>
        <ul className="recovery-codes">
          {recoveryCodes.map((value) => (
            <li key={value}>{value}</li>
          ))}
        </ul>
        <div className="auth-codes-actions">
          <button
            className="btn btn-secondary"
            type="button"
            onClick={() => {
              const url = URL.createObjectURL(
                new Blob([recoveryCodes.join("\n")], { type: "text/plain" }),
              );
              const link = document.createElement("a");
              link.href = url;
              link.download = "cogore-recovery-codes.txt";
              link.click();
              setTimeout(() => URL.revokeObjectURL(url), 1000);
            }}
          >
            {t("auth.codes.save")}
          </button>
          <button type="button" className="btn btn-primary primary-action" onClick={close}>
            {t("auth.codes.done")}
          </button>
        </div>
      </dialog>
    );
  return (
    <dialog
      ref={dialog}
      className="auth-sheet"
      aria-labelledby="signin-title"
      onCancel={(event) => {
        event.preventDefault();
        if (!inflight.current) close();
      }}
    >
      <header>
        <h2 id="signin-title">
          {stage === "mfa"
            ? t("auth.verifySignIn")
            : stage === "age"
              ? t("auth.age.title")
              : stage === "passkey-create"
                ? t("auth.passkey.create")
                : stage === "passkey"
                  ? t("auth.passkey.signIn")
                  : t("auth.signIn")}
        </h2>
        <button className="btn btn-text" type="button" disabled={busy} onClick={close}>
          {t("common.close")}
        </button>
      </header>
      <p>
        {stage === "email"
          ? t("auth.lead.email")
          : stage === "code"
            ? t("auth.lead.code", { email })
            : stage === "age"
              ? t("auth.age.lead")
              : stage === "mfa"
                ? t("auth.lead.mfa")
                : stage === "passkey-create"
                  ? t("auth.lead.passkeyCreate")
                  : t("auth.lead.passkey")}
      </p>
      {stage === "age" && (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            if (adult) verify(code);
          }}
        >
          <AgeCheck checked={adult} onChange={setAdult} disabled={busy} />
          {error && (
            <p className="form-error" role="alert">
              {error}
            </p>
          )}
          <button
            className="btn btn-primary primary-action"
            type="submit"
            disabled={busy || !adult}
          >
            {busy ? t("auth.wait") : t("auth.age.create")}
          </button>
          <button
            type="button"
            className="btn btn-secondary auth-text-action"
            disabled={busy}
            onClick={() => {
              setStage("email");
              setCode("");
              setError("");
            }}
          >
            {t("auth.useOtherEmail")}
          </button>
        </form>
      )}
      {!stage.startsWith("passkey") && stage !== "age" && (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            if (stage === "email") send();
            else verify(code);
          }}
        >
          {stage === "email" ? (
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
                onChange={(event) => {
                  setEmail(event.target.value);
                  setEmailStarted(true);
                }}
                disabled={busy}
              />
            </label>
          ) : stage === "mfa" && method === "recovery" ? (
            <label>
              {t("auth.recoveryCode")}
              <input
                value={code}
                onChange={(event) => setCode(event.target.value)}
                autoComplete="off"
                autoCapitalize="none"
                autoCorrect="off"
                spellCheck={false}
                enterKeyHint="go"
                required
                disabled={busy}
              />
            </label>
          ) : (
            <CodeInput key={stage} value={code} onChange={changeCode} disabled={busy} />
          )}
          {stage === "email" && emailStarted && (
            <Turnstile onToken={setToken} version={challengeVersion} />
          )}
          {error && (
            <p className="form-error" role="alert">
              {error}
            </p>
          )}
          <button
            className="btn btn-primary primary-action"
            type="submit"
            disabled={
              busy ||
              (stage === "email" &&
                (!token || !email || (cooldown > 0 && email.trim().toLowerCase() === sentEmail))) ||
              (stage !== "email" && code.length < 6)
            }
          >
            {busy ? t("auth.wait") : stage === "email" ? t("auth.sendCode") : t("auth.verify")}
          </button>
          {stage === "email" && cooldown > 0 && email.trim().toLowerCase() === sentEmail && (
            <p role="status">{t("auth.cooldown", { seconds: cooldown })}</p>
          )}
        </form>
      )}
      {stage === "code" && (
        <div className="auth-options">
          <button
            className="btn btn-text"
            type="button"
            onClick={() => {
              setStage("email");
              setCode("");
              setError("");
            }}
            disabled={busy}
          >
            {t("auth.changeEmail")}
          </button>
          <button
            className="btn btn-text"
            type="button"
            disabled={busy || cooldown > 0}
            onClick={() => {
              setStage("email");
              setError("");
            }}
          >
            {cooldown > 0 ? t("auth.resendIn", { seconds: cooldown }) : t("auth.resend")}
          </button>
        </div>
      )}
      {stage === "mfa" && (
        <div className="auth-options">
          <button
            className="btn btn-text"
            type="button"
            onClick={() => {
              setMethod(method === "totp" ? "recovery" : "totp");
              setCode("");
              setError("");
            }}
          >
            {method === "totp" ? t("auth.useRecovery") : t("auth.useAuthenticator")}
          </button>
          <button
            className="btn btn-text"
            type="button"
            disabled={busy}
            onClick={() =>
              void run(async () => {
                await holdSignInCompletion();
                const challenge = result(
                  await api.POST("/v1/auth/2fa/passkey/start", {
                    ...mutation,
                    body: { pendingToken: pending },
                  }),
                );
                await complete(
                  result(
                    await api.POST("/v1/auth/2fa/passkey/finish", {
                      ...mutation,
                      body: { ...(await getPasskey(challenge)), pendingToken: pending },
                    }),
                  ),
                );
              })
            }
          >
            {t("auth.passkey.use")}
          </button>
        </div>
      )}
      {stage === "email" && (
        <div className="auth-options auth-signin-options" aria-busy={methods === undefined}>
          {github && (
            <a
              className="btn btn-secondary auth-text-action"
              href={githubStart(currentPage(location))}
            >
              <GithubMark />
              {t("auth.age.github")}
            </a>
          )}
          <button
            type="button"
            className="btn btn-secondary auth-text-action"
            disabled={busy}
            onClick={() => {
              setStage("passkey");
              setError("");
            }}
          >
            {t("auth.passkey.useA")}
          </button>
        </div>
      )}
      {stage.startsWith("passkey") && (
        <div className="auth-next">
          {stage === "passkey-create" && (
            <>
              <AgeCheck checked={adult} onChange={setAdult} disabled={busy} />
              <Turnstile onToken={setToken} version={challengeVersion} />
            </>
          )}
          {error && (
            <p className="form-error" role="alert">
              {error}
            </p>
          )}
          {stage === "passkey" ? (
            <>
              <button
                type="button"
                className="btn btn-primary primary-action"
                disabled={busy}
                onClick={() =>
                  void run(async () => {
                    await holdSignInCompletion();
                    await complete(await passkeyLogin());
                  })
                }
              >
                {t("auth.passkey.use")}
              </button>
              <button
                type="button"
                className="btn btn-secondary auth-text-action"
                disabled={busy}
                onClick={() => {
                  setToken("");
                  setError("");
                  setStage("passkey-create");
                }}
              >
                {t("auth.passkey.create")}
              </button>
            </>
          ) : (
            <button
              type="button"
              className="btn btn-primary primary-action"
              disabled={busy || !token || !adult}
              onClick={() =>
                void run(async () => {
                  await holdSignInCompletion();
                  try {
                    const challenge = result(
                      await api.POST("/v1/auth/passkey/register/start", {
                        ...mutation,
                        body: {
                          locale: document.documentElement.lang || "en",
                          turnstile: token,
                          ageConfirmed: adult,
                        },
                      }),
                    );
                    await complete(
                      result(
                        await api.POST("/v1/auth/passkey/register/finish", {
                          ...mutation,
                          body: await createPasskey(challenge),
                        }),
                      ),
                    );
                  } finally {
                    setToken("");
                    setChallengeVersion((value) => value + 1);
                  }
                })
              }
            >
              {t("auth.passkey.createHere")}
            </button>
          )}
          <button
            type="button"
            className="btn btn-secondary auth-text-action"
            disabled={busy}
            onClick={() => {
              setStage("email");
              setError("");
              setToken("");
              setChallengeVersion((value) => value + 1);
            }}
          >
            {t("auth.useEmail")}
          </button>
        </div>
      )}
      <p className="auth-footnote">
        {t("auth.footnote")} {stage !== "email" && <a href="/recover">{t("auth.recover")}</a>}
      </p>
    </dialog>
  );
}
