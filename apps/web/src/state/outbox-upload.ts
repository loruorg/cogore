import { api, mutation, result } from "../lib/api";
import { accountsEnabled } from "../lib/features";
import { localDB, practiceNoteKey } from "./local";
import { outboxChanged } from "./outbox-events";
import { completionIsHeld, withSignInLock } from "./signin-completion";

let flushing: Promise<boolean> | undefined;
export function flushOutbox(): Promise<boolean> {
  flushing ??= flush().finally(() => {
    flushing = undefined;
  });
  return flushing;
}
async function flush(): Promise<boolean> {
  if (!accountsEnabled || !navigator.onLine) return false;
  try {
    return await withSignInLock(async () => {
      if (await completionIsHeld()) return false;
      const db = await localDB();
      // An empty outbox needs no account request, so a guest's visit sends none.
      if (!(await db.getAll("outbox")).some((entry) => entry.status === "waiting")) return true;
      const current = await api.GET("/v1/me", { signal: AbortSignal.timeout(5_000) });
      if (!current.response.ok) return current.response.status === 401;
      const user = result(current);
      const entries = (await db.getAll("outbox")).filter(
        (entry) => entry.userId === user.id && entry.status === "waiting",
      );
      for (const entry of entries) {
        const response = await api.POST("/v1/runs", {
          ...mutation,
          signal: AbortSignal.timeout(30_000),
          headers: { "Idempotency-Key": entry.id },
          body: entry.body,
        });
        if (response.response.ok) {
          // A Daily pass that arrives after its day is saved as practice. Keep the reason
          // for the play report before the entry goes (RET-15).
          const reason = response.data?.practiceReason;
          if (reason) await db.put("uploadReceipts", reason, practiceNoteKey(entry.id));
          await db.delete("outbox", entry.id);
        } else if (
          response.response.status === 401 ||
          response.response.status === 429 ||
          response.response.status >= 500
        )
          return response.response.status === 401;
        else
          await db.put("outbox", {
            ...entry,
            attempts: entry.attempts + 1,
            status: "rejected",
            error: response.error?.detail || "The server could not verify this run.",
          });
        outboxChanged();
      }
      return true;
    });
  } catch {
    // Failed requests stay in IndexedDB until the next connection or app start.
    return false;
  }
}
let listening = false;
export function startOutbox() {
  if (listening) return;
  if (typeof document !== "undefined") {
    listening = true;
    window.addEventListener("online", online);
    document.addEventListener("visibilitychange", visible);
    document.addEventListener("cogore:player", online);
  }
  void flushOutbox();
}
function online() {
  void flushOutbox();
}
function visible() {
  if (!document.hidden) void flushOutbox();
}
export function stopOutbox() {
  if (!listening) return;
  listening = false;
  window.removeEventListener("online", online);
  document.removeEventListener("visibilitychange", visible);
  document.removeEventListener("cogore:player", online);
}
