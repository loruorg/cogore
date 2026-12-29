import { type ReactNode, useEffect, useRef, useState } from "react";
import { type ApiTypes, api, errorText, mutation, result } from "../../lib/api";
import { useMessages } from "../../lib/i18n";
import { CodeInput } from "../auth/CodeInput";
import { getPasskey } from "../auth/passkeys";
import { Turnstile } from "../auth/Turnstile";

export function Sheet({
  title,
  close,
  children,
}: {
  title: string;
  close: () => void;
  children: ReactNode;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const { t } = useMessages();
  useEffect(() => {
    const active = document.activeElement;
    dialog.current?.showModal();
    return () => {
      if (active instanceof HTMLElement) active.focus();
    };
  }, []);
  return (
    <dialog
      className="auth-sheet"
      ref={dialog}
      aria-label={title}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
    >
      <header>
        <h2>{title}</h2>
        <button type="button" onClick={close}>
          {t("common.close")}
        </button>
      </header>
      {children}
    </dialog>
  );
}
export function StepUp({
  user,
  action,
  close,
  destructive,
}: {
  user: ApiTypes["User"];
  action: () => Promise<void>;
  close: () => void;
  destructive: boolean;
}) {
  const { t } = useMessages();
  const [token, setToken] = useState(""),
    [code, setCode] = useState(""),
    [sent, setSent] = useState(false),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  async function run(fn: () => Promise<void>) {
    setBusy(true);
    setError("");
    try {
      await fn();
    } catch (error) {
      setError(errorText(error));
    } finally {
      setBusy(false);
    }
  }
  return (
    <Sheet
      title={destructive ? t("settings.privacy.delete") : t("settings.security.verifyChange")}
      close={close}
    >
      <p>{destructive ? t("settings.security.deleteLead") : t("settings.security.verifyLead")}</p>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void run(async () => {
            result(
              await api.POST("/v1/me/step-up", {
                ...mutation,
                body: { method: user.mfaEnabled ? "totp" : "email", code },
              }),
            );
            await action();
            close();
          });
        }}
      >
        {user.mfaEnabled || sent ? (
          <CodeInput value={code} onChange={setCode} disabled={busy} />
        ) : user.email ? (
          <>
            <Turnstile onToken={setToken} />
            <button
              type="button"
              disabled={busy || !token}
              onClick={() =>
                void run(async () => {
                  result(
                    await api.POST("/v1/me/step-up/email/start", {
                      ...mutation,
                      body: { turnstile: token },
                    }),
                  );
                  setSent(true);
                })
              }
            >
              {t("auth.sendCode")}
            </button>
          </>
        ) : null}
        {(user.mfaEnabled || sent) && (
          <button className="primary-action" type="submit" disabled={busy || code.length !== 6}>
            {destructive ? t("settings.security.confirmDelete") : t("auth.verify")}
          </button>
        )}
        {user.hasPasskeys && (
          <button
            type="button"
            disabled={busy}
            onClick={() =>
              void run(async () => {
                const challenge = result(await api.POST("/v1/me/step-up/passkey/start", mutation));
                result(
                  await api.POST("/v1/me/step-up/passkey/finish", {
                    ...mutation,
                    body: await getPasskey(challenge),
                  }),
                );
                await action();
                close();
              })
            }
          >
            {t("auth.passkey.use")}
          </button>
        )}
        {error && <p role="alert">{error}</p>}
      </form>
    </Sheet>
  );
}
