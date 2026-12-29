import { useEffect, useRef } from "react";
import { useMessages } from "../../lib/i18n";

type Props = {
  busy: boolean;
  error: string;
  choose: (keep: boolean) => void;
};

/** Shared wording and actions for every completed sign-in method. */
export function ProgressChoice({ busy, error, choose }: Props) {
  const { t } = useMessages();
  return (
    <>
      <header>
        <h2 id="claim-progress-title">{t("auth.progress.title")}</h2>
        <button className="btn btn-text" type="button" disabled={busy} onClick={() => choose(true)}>
          {t("common.close")}
        </button>
      </header>
      <p>{t("auth.progress.lead")}</p>
      <p className="auth-footnote">{t("auth.progress.note")}</p>
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
      <div className="auth-next">
        <button
          type="button"
          className="btn btn-primary primary-action"
          disabled={busy}
          onClick={() => choose(true)}
        >
          {t("auth.progress.account")}
        </button>
        <button
          type="button"
          className="btn btn-secondary auth-text-action"
          disabled={busy}
          onClick={() => choose(false)}
        >
          {t("auth.progress.device")}
        </button>
      </div>
    </>
  );
}

export function ProgressDialog(props: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const node = dialog.current;
    const active = document.activeElement;
    node?.showModal();
    return () => {
      node?.close();
      if (active instanceof HTMLElement) active.focus();
    };
  }, []);
  return (
    <dialog
      ref={dialog}
      className="auth-sheet"
      aria-labelledby="claim-progress-title"
      onCancel={(event) => {
        event.preventDefault();
        props.choose(true);
      }}
    >
      <ProgressChoice {...props} />
    </dialog>
  );
}
