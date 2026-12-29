import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { type Translate, useMessages } from "../../lib/i18n";
import { loadPlayer, usePlayer, useSignInCompletion } from "../../state/player";
import { listenForCompletion } from "../../state/signin-completion";
import { RecoveryNotice } from "./RecoveryNotice";
import "./auth.css";

type SignInSheet = typeof import("./AuthSheet").AuthSheet;

function OpeningSignIn({
  close,
  reload,
  failed,
  verify,
  t,
}: {
  close: () => void;
  reload: () => void;
  failed: boolean;
  verify: boolean;
  t: Translate;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const title = useId();
  useLayoutEffect(() => {
    const node = dialog.current;
    node?.showModal();
    return () => node?.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      className="auth-sheet"
      aria-labelledby={title}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
    >
      <header>
        <h2 id={title}>{t(verify ? "auth.verifySignIn" : "auth.signIn")}</h2>
        <button type="button" onClick={close}>
          {t("common.close")}
        </button>
      </header>
      {failed ? (
        <>
          <p role="alert">{t("auth.openFailed")}</p>
          <button type="button" onClick={reload}>
            {t("auth.reload")}
          </button>
        </>
      ) : (
        <p role="status">{t("auth.opening")}</p>
      )}
    </dialog>
  );
}

export function AccountControl({
  external,
  managePlayer = true,
  recovery = true,
}: {
  external?: { request: number; returnFocus: () => void };
  managePlayer?: boolean;
  recovery?: boolean;
} = {}) {
  const trigger = useRef<HTMLButtonElement>(null);
  const account = useRef<HTMLAnchorElement>(null);
  const focusFrame = useRef<number | undefined>(undefined);
  const returnFocus = useRef(false);
  const held = useSignInCompletion();
  const { t } = useMessages();
  const user = usePlayer(),
    [open, setOpen] = useState(Boolean(external?.request)),
    [ready, setReady] = useState(false),
    [pending, setPending] = useState<string>();
  const [Sheet, setSheet] = useState<SignInSheet>();
  const [failed, setFailed] = useState(false);
  const requested = external?.request ?? 0;
  const lastRequest = useRef(requested);
  const externalFocus = external?.returnFocus;
  useLayoutEffect(() => {
    if (requested === lastRequest.current) return;
    lastRequest.current = requested;
    if (focusFrame.current !== undefined) cancelAnimationFrame(focusFrame.current);
    focusFrame.current = undefined;
    returnFocus.current = false;
    setOpen(true);
  }, [requested]);
  useEffect(() => {
    if (open || !returnFocus.current) return;
    // Child dialog cleanup restores its earlier focus. Run after that cleanup,
    // then select the current trigger (which can change after sign-in).
    const frame = requestAnimationFrame(() => {
      focusFrame.current = undefined;
      returnFocus.current = false;
      if (externalFocus) externalFocus();
      else (held || !user?.id ? trigger.current : account.current)?.focus();
    });
    focusFrame.current = frame;
    return () => {
      cancelAnimationFrame(frame);
      if (focusFrame.current === frame) focusFrame.current = undefined;
    };
  }, [open, held, user?.id, externalFocus]);
  useEffect(() => {
    if (!open || Sheet) return;
    let current = true;
    void import("./AuthSheet").then(
      (module) => {
        if (current) setSheet(() => module.AuthSheet);
      },
      () => {
        if (current) setFailed(true);
      },
    );
    return () => {
      current = false;
    };
  }, [open, Sheet]);
  useEffect(() => {
    setReady(true);
    if (managePlayer) void loadPlayer();
    const query = new URLSearchParams(location.hash.slice(1));
    if (query.get("signin") === "2fa" && query.get("pending")) {
      setPending(query.get("pending") ?? undefined);
      setOpen(true);
      query.delete("signin");
      query.delete("pending");
      history.replaceState(
        null,
        "",
        `${location.pathname}${location.search}${query.size ? `#${query}` : ""}`,
      );
    }
    const stop = managePlayer ? listenForCompletion(() => void loadPlayer()) : undefined;
    return () => {
      stop?.();
      if (focusFrame.current !== undefined) cancelAnimationFrame(focusFrame.current);
    };
  }, [managePlayer]);
  function close() {
    returnFocus.current = true;
    setOpen(false);
    setPending(undefined);
    setFailed(false);
  }
  return (
    <>
      {recovery && <RecoveryNotice />}
      {external ? null : held && !open ? (
        <button
          ref={trigger}
          type="button"
          className="text-action"
          onClick={() => location.assign("/signin/link#complete")}
        >
          {t("auth.finishSignIn")}
        </button>
      ) : user ? (
        <a ref={account} href="/settings">
          {user.handle}
        </a>
      ) : (
        <button
          ref={trigger}
          className="text-action"
          type="button"
          disabled={!ready}
          onClick={() => {
            if (focusFrame.current !== undefined) cancelAnimationFrame(focusFrame.current);
            focusFrame.current = undefined;
            returnFocus.current = false;
            setOpen(true);
          }}
        >
          {t("auth.signIn")}
        </button>
      )}
      {open &&
        (Sheet ? (
          <Sheet pendingToken={pending} close={close} />
        ) : (
          <OpeningSignIn
            close={close}
            failed={failed}
            verify={Boolean(pending)}
            t={t}
            reload={() => {
              // Failed module loads can stay cached until navigation. Keep the
              // original 2FA return in its existing fragment for that reload.
              if (pending) {
                const query = new URLSearchParams(location.hash.slice(1));
                query.set("signin", "2fa");
                query.set("pending", pending);
                history.replaceState(null, "", `${location.pathname}${location.search}#${query}`);
              }
              location.reload();
            }}
          />
        ))}
    </>
  );
}
