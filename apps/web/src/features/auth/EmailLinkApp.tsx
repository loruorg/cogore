import { useCallback, useEffect, useRef, useState } from "react";
import { ApiError, type ApiTypes, api, errorText, mutation, result } from "../../lib/api";
import { useMessages } from "../../lib/i18n";
import { withNodes } from "../../lib/i18n-rich";
import { hasGuestProgressToChoose } from "../../state/challenge-identity";
import {
  finishSignIn,
  getPlayer,
  holdSignInCompletion,
  loadPlayer,
  usePlayer,
} from "../../state/player";
import { AgeCheck, ageRequired } from "./AgeCheck";
import { AuthSheet } from "./AuthSheet";
import { CodeInput } from "./CodeInput";
import { GithubMark } from "./GithubMark";
import {
  currentPage,
  type GithubProblem,
  githubProblem,
  githubStart,
  pageAfterSignIn,
} from "./github";
import { signInMethods } from "./methods";
import { ProgressDialog } from "./ProgressChoice";
import "./auth.css";

async function finish(user: ApiTypes["User"], keep: boolean) {
  await finishSignIn(user, keep);
  const next = pageAfterSignIn(location.search, location.origin);
  history.replaceState(null, "", location.pathname);
  location.replace(next);
}

export default function EmailLinkApp() {
  const [token, setToken] = useState("");
  const [preview, setPreview] = useState<ApiTypes["EmailLinkPreview"]>();
  const [error, setError] = useState("");
  // A fixed problem shows in the page language, even when it is set before the catalog loads.
  const [problem, setProblem] = useState<"invalid" | "incomplete">();
  const [busy, setBusy] = useState(false);
  const [needsSignIn, setNeedsSignIn] = useState(false);
  const [retrySignIn, setRetrySignIn] = useState(false);
  const [signedIn, setSignedIn] = useState<ApiTypes["User"]>();
  const inflight = useRef(false);
  const { t } = useMessages();
  // A member who connects GitHub from Settings is signed in already.
  const signedInBefore = usePlayer() !== null;
  // A new account needs the answer "I am 16 or older" before it exists.
  const [needsAge, setNeedsAge] = useState(false),
    [adult, setAdult] = useState(false),
    [githubAge, setGithubAge] = useState(false);
  const [githubStop, setGithubStop] = useState<GithubProblem>();
  // An account has the email of this GitHub account. The code from that email connects them.
  const [githubFlow, setGithubFlow] = useState(""),
    [code, setCode] = useState("");
  const complete = useCallback(async (user: ApiTypes["User"]) => {
    await holdSignInCompletion();
    history.replaceState(null, "", `${location.pathname}${location.search}#complete`);
    if (await hasGuestProgressToChoose()) setSignedIn(user);
    else await finish(user, true);
  }, []);
  useEffect(() => {
    const hash = new URLSearchParams(location.hash.slice(1));
    if (hash.has("github")) {
      const reason = hash.get("github"),
        flow = hash.get("flow");
      history.replaceState(null, "", `${location.pathname}${location.search}`);
      if (reason === "confirm" && flow) setGithubFlow(flow);
      else {
        setGithubStop(githubProblem(reason));
        setNeedsSignIn(true);
        void loadPlayer();
      }
      return;
    }
    if (location.hash === "#age=github") {
      history.replaceState(null, "", `${location.pathname}${location.search}`);
      // GitHub sign-in is optional. When the API has it off, this link is not valid.
      void signInMethods().then(({ github }) => {
        if (github) setGithubAge(true);
        else {
          setProblem("invalid");
          setNeedsSignIn(true);
        }
      });
      return;
    }
    if (location.hash === "#complete") {
      void holdSignInCompletion()
        .then(() => api.GET("/v1/me"))
        .then((response) => complete(result(response)))
        .catch((error) => {
          if (error instanceof ApiError && error.status === 401) {
            setNeedsSignIn(true);
            setProblem("incomplete");
          } else setError(errorText(error));
        });
      return;
    }
    const value = hash.get("t");
    if (!value) {
      setProblem("invalid");
      return;
    }
    setToken(value);
    // Preview does not consume the token or create a session.
    void api
      .POST("/v1/auth/email/link/preview", { ...mutation, body: { t: value } })
      .then((response) => setPreview(result(response)))
      .catch((error) => setError(errorText(error)));
  }, [complete]);
  function connectGithub(value: string) {
    if (inflight.current) return;
    inflight.current = true;
    setBusy(true);
    setError("");
    void (async () => {
      const auth = result(
        await api.POST("/v1/auth/github/confirm", {
          ...mutation,
          body: { flow: githubFlow, code: value },
        }),
      );
      if (auth.needs2fa && auth.pendingToken)
        location.replace(`/settings#signin=2fa&pending=${encodeURIComponent(auth.pendingToken)}`);
      else if (auth.user) await complete(auth.user);
    })()
      .catch((error) => setError(errorText(error)))
      .finally(() => {
        inflight.current = false;
        setBusy(false);
      });
  }
  if (signedIn)
    return (
      <>
        <p>{t("auth.link.complete")}</p>
        <ProgressDialog
          busy={busy}
          error={error}
          choose={(keep) => {
            if (inflight.current) return;
            inflight.current = true;
            setBusy(true);
            setError("");
            void finish(signedIn, keep)
              .catch((error) => setError(errorText(error)))
              .finally(() => {
                inflight.current = false;
                setBusy(false);
              });
          }}
        />
      </>
    );
  return (
    <div className="recovery-form link-form">
      {preview ? (
        <>
          <p>
            {withNodes(t("auth.link.signInAs"), { email: <strong>{preview.maskedEmail}</strong> })}
          </p>
          {needsAge && (
            <>
              <h2>{t("auth.age.title")}</h2>
              <p>{t("auth.age.lead")}</p>
              <AgeCheck checked={adult} onChange={setAdult} disabled={busy} />
            </>
          )}
          <button
            className="btn btn-primary primary-action"
            type="button"
            disabled={busy || (needsAge && !adult)}
            onClick={() => {
              if (inflight.current) return;
              inflight.current = true;
              setBusy(true);
              setError("");
              void (async () => {
                await holdSignInCompletion();
                const response = await api.POST("/v1/auth/email/link", {
                  ...mutation,
                  body: { t: token, ...(needsAge ? { ageConfirmed: adult } : {}) },
                });
                if (ageRequired(response)) {
                  setNeedsAge(true);
                  return;
                }
                const auth = result(response);
                history.replaceState(null, "", location.pathname);
                if (auth.needs2fa && auth.pendingToken) {
                  location.replace(
                    `/settings#signin=2fa&pending=${encodeURIComponent(auth.pendingToken)}`,
                  );
                } else if (auth.user) {
                  await complete(auth.user);
                } else throw new Error("The sign-in response is not complete.");
              })()
                .catch((error) => {
                  setError(errorText(error));
                })
                .finally(() => {
                  inflight.current = false;
                  setBusy(false);
                });
            }}
          >
            {busy ? t("auth.wait") : needsAge ? t("auth.age.create") : t("auth.signIn")}
          </button>
        </>
      ) : githubAge ? (
        <>
          <h2>{t("auth.age.title")}</h2>
          <p>{t("auth.age.githubLead")}</p>
          <AgeCheck checked={adult} onChange={setAdult} />
          {adult ? (
            <a
              className="btn btn-primary primary-action"
              href={githubStart(currentPage(location), true)}
            >
              <GithubMark />
              {t("auth.age.github")}
            </a>
          ) : (
            <button className="btn btn-primary primary-action" type="button" disabled>
              <GithubMark />
              {t("auth.age.github")}
            </button>
          )}
        </>
      ) : githubFlow ? (
        <>
          <h2>{t("auth.github.confirmTitle")}</h2>
          <p>{t("auth.github.confirmLead")}</p>
          <form
            onSubmit={(event) => {
              event.preventDefault();
              connectGithub(code);
            }}
          >
            <CodeInput
              value={code}
              onChange={(value) => {
                setCode(value);
                if (value.length === 6) connectGithub(value);
              }}
              disabled={busy}
            />
            <button
              className="btn btn-primary primary-action"
              type="submit"
              disabled={busy || code.length !== 6}
            >
              {busy ? t("auth.wait") : t("auth.github.confirm")}
            </button>
          </form>
        </>
      ) : (
        !error && !problem && !githubStop && <p role="status">{t("auth.link.checking")}</p>
      )}
      {(error || problem || githubStop) && (
        <p role="alert">
          {githubStop
            ? t(`auth.github.${githubStop}`)
            : problem
              ? t(`auth.link.${problem}`)
              : error}
        </p>
      )}
      {githubStop && signedInBefore && (
        <a className="btn btn-primary primary-action" href="/settings">
          {t("auth.github.settings")}
        </a>
      )}
      {needsSignIn && !(githubStop && signedInBefore) && (
        <button
          type="button"
          className="btn btn-primary primary-action"
          onClick={() => setRetrySignIn(true)}
        >
          {t("auth.link.again")}
        </button>
      )}
      {retrySignIn && (
        <AuthSheet
          close={() => {
            setRetrySignIn(false);
            if (getPlayer()) location.replace(pageAfterSignIn(location.search, location.origin));
          }}
        />
      )}
      <p>
        <a href="/">{t("auth.link.home")}</a>
      </p>
    </div>
  );
}
