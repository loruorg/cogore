import { useEffect, useState } from "react";
import { useMessages } from "../../lib/i18n";
import { localDB, practiceNoteKey } from "../../state/local";
import { flushOutbox } from "../../state/outbox";
import { usePlayer } from "../../state/player";
export function SyncStatus({ uploadId = null }: { uploadId?: string | null }) {
  const { t } = useMessages();
  const user = usePlayer(),
    [waiting, setWaiting] = useState(0),
    [failed, setFailed] = useState(""),
    [practice, setPractice] = useState<string | undefined>();
  useEffect(() => {
    const update = () => {
      void localDB()
        .then(async (db) => {
          const entries = await db.getAll("outbox");
          const owned = entries.filter((entry) => entry.userId === user?.id);
          setWaiting(owned.filter((entry) => entry.status === "waiting").length);
          setFailed(owned.find((entry) => entry.status === "rejected")?.error ?? "");
          // The server saved this upload as practice (RET-15).
          setPractice(
            uploadId ? await db.get("uploadReceipts", practiceNoteKey(uploadId)) : undefined,
          );
        })
        .catch(() => {});
    };
    update();
    document.addEventListener("cogore:outbox", update);
    return () => document.removeEventListener("cogore:outbox", update);
  }, [user?.id, uploadId]);
  if (!user)
    return (
      <p className="report-sync" role="status" aria-label={t("play.syncLabel")}>
        {t("play.syncDevice")}
      </p>
    );
  return (
    <p className="report-sync" role="status" aria-label={t("play.syncLabel")}>
      {failed ||
        (waiting
          ? t("play.syncWaiting", { count: waiting })
          : practice === "day_ended"
            ? t("play.practiceSaved")
            : t("play.synced"))}
      {waiting > 0 && (
        <button className="btn btn-text" type="button" onClick={() => void flushOutbox()}>
          {t("play.syncNow")}
        </button>
      )}
    </p>
  );
}
