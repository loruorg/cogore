import { localDB } from "./local";

export const completionKey = "signin-completion";
const signalKey = "cogore:signin-completion";

/** Serialize consent changes with queue writes, claims, and actual uploads in every tab and worker. */
export function withSignInLock<T>(action: () => Promise<T>): Promise<T> {
  return navigator.locks.request("cogore:signin-completion", action);
}
export async function completionIsHeld() {
  return Boolean(await (await localDB()).get("boardState", completionKey));
}
export function completionChanged() {
  if (typeof document === "undefined") return;
  document.dispatchEvent(new CustomEvent("cogore:signin-completion"));
  // This is a notification only. IndexedDB is the source of truth.
  try {
    localStorage.setItem(signalKey, crypto.randomUUID());
  } catch {
    // App start and focus also read the durable hold.
  }
}
export async function holdCompletion() {
  await withSignInLock(async () => {
    const db = await localDB();
    if (!(await db.get("boardState", completionKey)))
      await db.put("boardState", crypto.randomUUID(), completionKey);
  });
  completionChanged();
}
export function listenForCompletion(listener: () => void) {
  const storage = (event: StorageEvent) => {
    if (event.key === signalKey) listener();
  };
  document.addEventListener("cogore:signin-completion", listener);
  window.addEventListener("storage", storage);
  window.addEventListener("focus", listener);
  return () => {
    document.removeEventListener("cogore:signin-completion", listener);
    window.removeEventListener("storage", storage);
    window.removeEventListener("focus", listener);
  };
}
