import { type ApiTypes, api, mutation, result } from "../lib/api";
import { accountsEnabled } from "../lib/features";
import { recordChallengeChoiceLocked } from "./challenge-identity";
import { guest, keptGuestRuns, localDB, setGuestClaimPolicy, writeSettings } from "./local";
import {
  completionChanged,
  completionIsHeld,
  completionKey,
  holdCompletion,
  withSignInLock,
} from "./signin-completion";

let user: ApiTypes["User"] | null = null;
const listeners = new Set<() => void>();
let completionHeld = false;
export async function holdSignInCompletion() {
  await holdCompletion();
  completionHeld = true;
  setPlayer(null);
}
export function subscribePlayer(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}
export function signInCompletionSnapshot() {
  return completionHeld;
}
export function setPlayer(value: ApiTypes["User"] | null) {
  user = value;
  for (const listener of listeners) listener();
  if (typeof document !== "undefined") document.dispatchEvent(new CustomEvent("cogore:player"));
}
export function getPlayer() {
  return user;
}
/**
 * The local "signed in" marker: the account id that the last good `/v1/me` or a finished
 * sign-in wrote, in IndexedDB and in localStorage. A guest has no marker, so a first visit
 * sends no account request (LAND-08).
 */
const signedInMarker = "account";
const signedInStorageKey = "cogore:signed-in";
function storedMarker() {
  try {
    return localStorage.getItem(signedInStorageKey);
  } catch {
    return null;
  }
}
async function markSignedIn(id: string | null) {
  try {
    if (id) localStorage.setItem(signedInStorageKey, id);
    else localStorage.removeItem(signedInStorageKey);
  } catch {
    // IndexedDB keeps the marker when localStorage is not available.
  }
  const db = await localDB();
  if (id) await db.put("boardState", id, signedInMarker);
  else await db.delete("boardState", signedInMarker);
}
async function hasSignedInMarker() {
  return Boolean(storedMarker() || (await (await localDB()).get("boardState", signedInMarker)));
}
let loading: Promise<void> | undefined;
export function loadPlayer() {
  if (!accountsEnabled) return Promise.resolve();
  loading ??= withSignInLock(async () => {
    completionHeld = await completionIsHeld();
    if (completionHeld) {
      setPlayer(null);
      return;
    }
    if (!(await hasSignedInMarker())) {
      setPlayer(null);
      return;
    }
    const response = await api.GET("/v1/me", { signal: AbortSignal.timeout(5_000) });
    if (response.response.status === 401) {
      await markSignedIn(null);
      setPlayer(null);
    } else {
      const player = result(response);
      await markSignedIn(player.id);
      setPlayer(player);
    }
  })
    .catch(() => {})
    .finally(() => {
      loading = undefined;
    });
  return loading;
}
export async function finishSignIn(value: ApiTypes["User"], keepProgress: boolean) {
  let completed = false;
  await withSignInLock(async () => {
    const current = result(await api.GET("/v1/me", { signal: AbortSignal.timeout(5_000) }));
    if (current.id !== value.id) throw new Error("The account changed. Open Finish sign-in again.");
    // Another tab can complete the same choice. It must not be changed or claimed twice.
    if (!(await completionIsHeld())) return;
    await setGuestClaimPolicy(value.id, keepProgress);
    await recordChallengeChoiceLocked(value.id, keepProgress);
    await writeSettings({
      prefs: value.prefs,
      locale: value.locale,
      updatedAt: new Date().toISOString(),
    });
    if (keepProgress) {
      const entries = await (await localDB()).getAll("progress");
      if (entries.length)
        result(
          await api.POST("/v1/me/progress/claim", {
            ...mutation,
            signal: AbortSignal.timeout(30_000),
            body: { guestId: (await guest()).id, entries },
          }),
        );
    }
    await markSignedIn(value.id);
    await (await localDB()).delete("boardState", completionKey);
    completionHeld = false;
    setPlayer(value);
    completed = true;
  });
  completionChanged();
  // A kept guest win becomes a checked run of the account. Receipts stop a second upload.
  if (completed && keepProgress) {
    const { queueRun } = await import("./outbox");
    for (const { attemptId, run } of await keptGuestRuns())
      await queueRun(value.id, run, attemptId);
  }
}
export async function signOut() {
  await withSignInLock(async () => {
    result(await api.POST("/v1/auth/logout", mutation));
    await markSignedIn(null);
    await (await localDB()).delete("boardState", completionKey);
    completionHeld = false;
    setPlayer(null);
  });
  completionChanged();
}
