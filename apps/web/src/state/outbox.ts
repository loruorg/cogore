import type { ApiTypes } from "../lib/api";
import { localDB } from "./local";
import { outboxChanged } from "./outbox-events";
import { requestAutomaticUpload, uploadModule } from "./outbox-service";
import { completionIsHeld, withSignInLock } from "./signin-completion";

export async function queueRun(userId: string, body: ApiTypes["RunRequest"], attemptId: string) {
  const queued = await withSignInLock(async () => {
    if (await completionIsHeld()) return null;
    const db = await localDB(),
      tx = db.transaction(["outbox", "uploadReceipts"], "readwrite");
    const receipts = tx.objectStore("uploadReceipts"),
      receipt = `${userId}:${body.levelRef}:${attemptId}`;
    const previous = await receipts.get(receipt);
    if (previous) {
      await tx.done;
      return previous;
    }
    const id = crypto.randomUUID();
    await tx.objectStore("outbox").put({
      id,
      userId,
      body,
      createdAt: new Date().toISOString(),
      attempts: 0,
      status: "waiting",
    });
    await receipts.put(id, receipt);
    await tx.done;
    return id;
  });
  if (!queued) return null;
  outboxChanged();
  requestAutomaticUpload(true);
  return queued;
}
/** Explicit Sync loads the upload module at once. It does not wait for automatic upload. */
export async function flushOutbox(): Promise<boolean> {
  try {
    return await (await uploadModule()).flushOutbox();
  } catch {
    return false;
  }
}
if (typeof document !== "undefined") requestAutomaticUpload();
