import { useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { useMessages } from "../../lib/i18n";
import { localDB } from "../../state/local";
import { installApp, useInstallReady, useUpdateReady } from "../../state/pwa";
// The install guide uses the sign-in sheet look.
import "../auth/auth.css";
export function UpdateAction({ busy = false }: { busy?: boolean }) {
  const ready = useUpdateReady();
  const { t } = useMessages();
  return ready ? (
    <button
      className="btn btn-text"
      type="button"
      disabled={busy}
      onClick={() => document.dispatchEvent(new CustomEvent("cogore:activate-update"))}
    >
      {t("pwa.update")}
    </button>
  ) : null;
}
/** Shows after a few passed levels, or at once with minWins 0 (settings). */
export function InstallAction({ minWins = 3 }: { minWins?: number }) {
  const { t } = useMessages();
  const ready = useInstallReady(),
    [wins, setWins] = useState(0),
    [ios, setIos] = useState(false),
    [guide, setGuide] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null),
    trigger = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const update = () => {
      void localDB()
        .then((db) => db.getAll("progress"))
        .then((entries) => setWins(entries.filter((entry) => entry.firstPassAt).length))
        .catch(() => {});
    };
    setIos(
      /iPad|iPhone|iPod/.test(navigator.userAgent) &&
        !matchMedia("(display-mode: standalone)").matches,
    );
    update();
    document.addEventListener("cogore:progress", update);
    return () => document.removeEventListener("cogore:progress", update);
  }, []);
  useEffect(() => {
    if (guide) dialog.current?.showModal();
  }, [guide]);
  function close() {
    setGuide(false);
    requestAnimationFrame(() => trigger.current?.focus());
  }
  if (wins < minWins || (!ready && !ios)) return null;
  return (
    <>
      <button
        className="btn btn-secondary"
        type="button"
        ref={trigger}
        onClick={() => {
          if (ios) setGuide(true);
          else void installApp();
        }}
      >
        <Icon name="download" />
        {t("pwa.install")}
      </button>
      {guide && (
        <dialog
          className="auth-sheet"
          ref={dialog}
          aria-label={t("pwa.install")}
          onCancel={(event) => {
            event.preventDefault();
            close();
          }}
        >
          <header>
            <h2>{t("pwa.install")}</h2>
            <button className="btn btn-text" type="button" onClick={close}>
              {t("common.close")}
            </button>
          </header>
          <p>{t("pwa.iosGuide")}</p>
          <p>{t("pwa.offline")}</p>
        </dialog>
      )}
    </>
  );
}
