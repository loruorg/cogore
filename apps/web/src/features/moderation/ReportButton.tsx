import { localeFromPath, type MessageKey, type Messages, message } from "@cogore/i18n";
import { useEffect, useId, useRef, useState } from "react";
import { type ApiTypes, api, mutation } from "../../lib/api";
import { getPlayer, usePlayer } from "../../state/player";
import { AuthSheet } from "../auth/AuthSheet";
import { reportReason } from "./reason";
import "./report.css";

export type ReportTarget = {
  subjectKind: ApiTypes["ReportSubject"];
  subjectId: string;
};
function sameTarget(left: ReportTarget | null, right: ReportTarget | null) {
  return (
    !!left &&
    !!right &&
    left.subjectKind === right.subjectKind &&
    left.subjectId === right.subjectId
  );
}
const catalogs = import.meta.glob<Messages>("../../../../../packages/i18n/messages/*.json", {
  import: "default",
});
const labels = {
  profile: "moderation.report.profile",
  room: "moderation.report.room",
  chat_message: "moderation.report.chat",
  user_level: "moderation.report.level",
} satisfies Record<ApiTypes["ReportSubject"], MessageKey>;
type Text = (key: MessageKey) => string;

/** Keep this control mounted through account refreshes, including recovery codes. */
export function ReportButton({
  target,
  checking = false,
}: {
  target: ReportTarget | null;
  checking?: boolean;
}) {
  const player = usePlayer();
  const trigger = useRef<HTMLButtonElement>(null);
  const [mode, setMode] = useState<"closed" | "report" | "auth">("closed");
  const [subject, setSubject] = useState<ReportTarget | null>(null);
  const [texts, setTexts] = useState<Partial<Messages>>({});
  useEffect(() => {
    let current = true;
    const locale = localeFromPath(location.pathname);
    void catalogs[`../../../../../packages/i18n/messages/${locale}.json`]?.()
      .then((value) => {
        if (current) setTexts(value);
      })
      .catch(() => {});
    return () => {
      current = false;
    };
  }, []);
  const t: Text = (key) => message(key, texts);
  function close() {
    setMode("closed");
    setSubject(null);
    requestAnimationFrame(() => trigger.current?.focus());
  }
  return (
    <>
      {target && (
        <div className="report-entry">
          <button
            ref={trigger}
            className="btn btn-text"
            type="button"
            onClick={() => {
              setSubject({ ...target });
              setMode("report");
            }}
          >
            {t(labels[target.subjectKind])}
          </button>
        </div>
      )}
      {mode === "report" && subject && (
        <ReportDialog
          target={target}
          subject={subject}
          checking={checking}
          playerId={player?.id ?? null}
          t={t}
          close={close}
          signIn={() => setMode("auth")}
        />
      )}
      {mode === "auth" && (
        <AuthSheet
          close={() => {
            // The share recheck can still be pending. The report waits for its
            // checked target, while the auth sheet can finish recovery codes.
            if (getPlayer()) setMode("report");
            else close();
          }}
        />
      )}
    </>
  );
}

function ReportDialog({
  target,
  subject,
  checking,
  playerId,
  t,
  close,
  signIn,
}: {
  target: ReportTarget | null;
  subject: ReportTarget;
  checking: boolean;
  playerId: string | null;
  t: Text;
  close: () => void;
  signIn: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null),
    done = useRef<HTMLButtonElement>(null),
    titleId = useId(),
    reasonId = useId(),
    helpId = useId();
  const initialAccount = useRef(playerId),
    inflight = useRef(false);
  const latest = useRef({ target, playerId });
  latest.current = { target, playerId };
  const [reason, setReason] = useState(""),
    [busy, setBusy] = useState(false),
    [completed, setCompleted] = useState<{ target: ReportTarget; playerId: string } | null>(null),
    [error, setErrorKey] = useState<MessageKey | null>(null),
    [changed, setChanged] = useState(false),
    [online, setOnline] = useState(true);
  useEffect(() => {
    const node = dialog.current;
    node?.showModal();
    const update = () => setOnline(navigator.onLine);
    update();
    window.addEventListener("online", update);
    window.addEventListener("offline", update);
    return () => {
      node?.close();
      window.removeEventListener("online", update);
      window.removeEventListener("offline", update);
    };
  }, []);
  useEffect(() => {
    if (playerId !== initialAccount.current) {
      setReason("");
      setErrorKey("moderation.report.accountChanged");
      setChanged(true);
    }
    // A temporary null does not replace the subject selected before sign-in.
    if (target && !sameTarget(target, subject)) {
      setReason("");
      setErrorKey("moderation.report.unavailable");
      setChanged(true);
    }
  }, [playerId, target, subject]);
  async function send() {
    if (inflight.current || changed || checking || !target || !playerId) return;
    // Check at the mutation boundary as well as in the render effect.
    if (!sameTarget(target, subject)) {
      setReason("");
      setChanged(true);
      setErrorKey("moderation.report.unavailable");
      return;
    }
    const value = reportReason(reason);
    if (!value) {
      setErrorKey("moderation.report.required");
      return;
    }
    if (!navigator.onLine) {
      setErrorKey("moderation.report.offline");
      return;
    }
    if (getPlayer()?.id !== initialAccount.current) {
      setReason("");
      setErrorKey("moderation.report.accountChanged");
      setChanged(true);
      return;
    }
    inflight.current = true;
    const submittedTarget = { ...target },
      submittedAccount = playerId;
    setBusy(true);
    setErrorKey(null);
    try {
      const response = await api.POST("/v1/reports", {
        ...mutation,
        signal: AbortSignal.timeout(15_000),
        body: { ...submittedTarget, reason: value },
      });
      if (
        getPlayer()?.id !== submittedAccount ||
        latest.current.playerId !== submittedAccount ||
        (latest.current.target && !sameTarget(latest.current.target, submittedTarget))
      ) {
        setReason("");
        setChanged(true);
        setErrorKey("moderation.report.accountChanged");
        return;
      }
      if (response.response.status !== 201 || !response.data?.id) {
        setErrorKey(
          response.response.status === 429
            ? "moderation.report.limit"
            : response.response.status === 404 || response.response.status === 403
              ? "moderation.report.unavailable"
              : response.response.status === 401
                ? "moderation.report.accountChanged"
                : "moderation.report.failed",
        );
        return;
      }
      setReason("");
      setCompleted({ target: submittedTarget, playerId: submittedAccount });
    } catch {
      setErrorKey(navigator.onLine ? "moderation.report.failed" : "moderation.report.offline");
    } finally {
      inflight.current = false;
      setBusy(false);
    }
  }
  const sent =
    !!completed &&
    !changed &&
    completed.playerId === playerId &&
    sameTarget(completed.target, target);
  useEffect(() => {
    if (sent) done.current?.focus();
  }, [sent]);
  return (
    <dialog
      ref={dialog}
      className="moderation-report"
      aria-labelledby={titleId}
      aria-busy={busy}
      onCancel={(event) => {
        event.preventDefault();
        if (!busy) close();
      }}
    >
      <h2 id={titleId}>{t(sent ? "moderation.report.sent" : "moderation.report.title")}</h2>
      {sent ? (
        <>
          <p role="status">{t("moderation.report.received")}</p>
          <button ref={done} className="btn btn-secondary" type="button" onClick={close}>
            {t("moderation.report.close")}
          </button>
        </>
      ) : !playerId && !changed ? (
        <>
          <p>{t("moderation.report.signinHelp")}</p>
          <div className="report-actions">
            <button type="button" className="btn btn-primary report-primary" onClick={signIn}>
              {t("moderation.report.signin")}
            </button>
            <button className="btn btn-text" type="button" onClick={close}>
              {t("moderation.report.cancel")}
            </button>
          </div>
        </>
      ) : (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void send();
          }}
        >
          <label htmlFor={reasonId}>{t("moderation.report.reason")}</label>
          <textarea
            id={reasonId}
            name="reason"
            rows={5}
            maxLength={2000}
            value={reason}
            onChange={(event) => setReason(event.target.value)}
            aria-describedby={helpId}
            disabled={busy || changed}
          />
          <p id={helpId}>{t("moderation.report.privacy")}</p>
          {!target && (
            <p role="status">
              {t(checking ? "moderation.report.checking" : "moderation.report.unavailable")}
            </p>
          )}
          {!online && <p role="status">{t("moderation.report.offline")}</p>}
          {error && (
            <p className="report-error" role="alert">
              {t(error)}
            </p>
          )}
          <div className="report-actions">
            <button
              className="btn btn-primary report-primary"
              type="submit"
              disabled={
                busy ||
                !!completed ||
                changed ||
                checking ||
                !sameTarget(target, subject) ||
                !online
              }
            >
              {t(busy ? "moderation.report.sending" : "moderation.report.send")}
            </button>
            <button className="btn btn-text" type="button" disabled={busy} onClick={close}>
              {t("moderation.report.cancel")}
            </button>
          </div>
        </form>
      )}
    </dialog>
  );
}
