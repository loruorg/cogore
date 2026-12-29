import { useState } from "react";
import { createPortal } from "react-dom";
import { api, errorText, mutation, result } from "../../lib/api";
import { useMessages } from "../../lib/i18n";
import { dateText, withNodes } from "../../lib/i18n-rich";
import { loadPlayer, usePlayer } from "../../state/player";

export function RecoveryNotice({ actionHost }: { actionHost?: HTMLElement } = {}) {
  const user = usePlayer();
  const { locale, t } = useMessages();
  const [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  if (!user?.recovery) return null;
  const action = (
    <button
      type="button"
      disabled={busy}
      onClick={() => {
        setBusy(true);
        setError("");
        void api
          .POST("/v1/me/recovery/cancel", mutation)
          .then((response) => {
            result(response);
            return loadPlayer();
          })
          .catch((error) => setError(errorText(error)))
          .finally(() => setBusy(false));
      }}
    >
      {t("recovery.cancel.button")}
    </button>
  );
  return (
    <aside className="recovery-notice" aria-label={t("recovery.notice.label")}>
      <p>
        {withNodes(t("recovery.notice.text"), {
          time: (
            <time dateTime={user.recovery.eligibleAt}>
              {dateText(user.recovery.eligibleAt, locale)}
            </time>
          ),
        })}
      </p>
      {actionHost ? createPortal(action, actionHost) : action}
      {error && <p role="alert">{error}</p>}
    </aside>
  );
}
