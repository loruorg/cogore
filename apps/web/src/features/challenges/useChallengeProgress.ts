import type { CatalogDefaults } from "@cogore/board/canonical";
import type { BuiltChallenge, PartSpec, PriceTable } from "@cogore/schema";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  adoptGuestProgress,
  commitAccountProgress,
  flushChallengeAccount,
  hydrateChallengeAccount,
  readAccountProgress,
  startAccountAttempt,
} from "./account";
import { TransportError } from "./account/transport";
import { AccountError, type AccountView, type Scope } from "./account/types";
import {
  type ChallengeIdentity,
  type ChallengeProgress,
  newProgress,
  readProgress,
  restartProgress,
  writeProgress,
} from "./progress";
import type { ChallengeMessage } from "./QueueState";
import { recheckProgress } from "./restore";

export type SyncState = "synced" | "pending" | "rejected" | "history" | "syncing";
const sameRevision = (left: ChallengeProgress | null, right: ChallengeProgress | null) =>
  left === right ||
  (!!left &&
    !!right &&
    left.attemptId === right.attemptId &&
    left.revision === right.revision &&
    left.contentVersion === right.contentVersion &&
    left.simVersion === right.simVersion &&
    left.challengeId === right.challengeId);
const receiptState = (view: AccountView): SyncState =>
  view.attempt.receipts.length ===
  view.attempt.progress.stages.length + (view.attempt.progress.burnIn?.result ? 1 : 0)
    ? "synced"
    : "pending";
const blocksAccount = (cause: unknown) =>
  (cause instanceof AccountError && cause.code !== "unavailable") ||
  (cause instanceof TransportError &&
    cause.status >= 400 &&
    cause.status < 500 &&
    cause.status !== 408 &&
    cause.status !== 429) ||
  (cause instanceof Error && cause.message === "challenge.invalidProgress");

/** The caller remounts this hook when the account or completion hold changes. */
export function useChallengeProgress(
  identity: ChallengeIdentity,
  challenge: BuiltChallenge,
  prices: Record<string, PriceTable>,
  defaults: CatalogDefaults,
  ownerId: string | null,
  t: ChallengeMessage,
  enabled: boolean,
  catalog?: PartSpec[],
) {
  const scope = useMemo<Scope | null>(
    () =>
      ownerId
        ? { ownerId, identity, challenge, prices, defaults, ...(catalog ? { catalog } : {}) }
        : null,
    [ownerId, identity, challenge, prices, defaults, catalog],
  );
  const [progress, setProgress] = useState<ChallengeProgress | null>(null);
  const currentProgress = useRef(progress);
  const [ready, setReady] = useState(false);
  const [older, setOlder] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [syncState, setSyncState] = useState<SyncState>("pending");
  const generation = useRef(0);
  const action = useRef(false);
  const syncing = useRef(false);
  const assign = useCallback((next: ChallengeProgress | null) => {
    currentProgress.current = next;
    setProgress(next);
  }, []);
  const errorText = useCallback(
    (cause: unknown) =>
      cause instanceof Error && cause.message.startsWith("challenge.")
        ? t(cause.message as Parameters<ChallengeMessage>[0])
        : t("challenge.unavailable"),
    [t],
  );
  const sync = useCallback(
    async (refresh = false) => {
      if (!scope || syncing.current || action.current) return;
      const captured = generation.current;
      const previous = currentProgress.current;
      syncing.current = true;
      setSyncState("syncing");
      try {
        const status = await flushChallengeAccount(scope);
        if (captured !== generation.current) return;
        if (action.current || !sameRevision(currentProgress.current, previous)) {
          setSyncState("pending");
          return;
        }
        if (status === "history") {
          assign(null);
          setError(t("challenge.syncHistory"));
          setSyncState("history");
          return;
        }
        const next =
          status === "rejected"
            ? null
            : refresh
              ? await hydrateChallengeAccount(scope)
              : await readAccountProgress(scope);
        if (captured !== generation.current) return;
        // A concurrent local stage or reset wins over this earlier visible read.
        if (!action.current && sameRevision(currentProgress.current, previous)) {
          if (next) assign(next.attempt.progress);
          setSyncState(status === "synced" && next ? receiptState(next) : status);
        } else setSyncState("pending");
      } catch (cause) {
        if (captured === generation.current) {
          const publish = !action.current && sameRevision(currentProgress.current, previous);
          if (publish && blocksAccount(cause)) {
            assign(null);
            setError(errorText(cause));
          }
          setSyncState(
            publish && cause instanceof AccountError && cause.code === "history"
              ? "history"
              : "pending",
          );
        }
      } finally {
        syncing.current = false;
      }
    },
    [scope, assign, errorText, t],
  );
  const restore = useCallback(async () => {
    const captured = ++generation.current;
    setReady(false);
    setError("");
    try {
      if (scope) {
        let saved = await readAccountProgress(scope);
        if (!saved) saved = await adoptGuestProgress(scope);
        if (captured !== generation.current) return;
        try {
          saved = (await hydrateChallengeAccount(scope)) ?? saved;
        } catch (cause) {
          if (!saved || blocksAccount(cause)) throw cause;
          if (captured === generation.current) setSyncState("pending");
        }
        if (captured !== generation.current) return;
        assign(saved?.attempt.progress ?? null);
        setSyncState(saved ? receiptState(saved) : "pending");
        setOlder(false);
      } else {
        const saved = await readProgress(identity, challenge);
        if (saved.progress)
          await recheckProgress(saved.progress, challenge, prices, undefined, catalog);
        if (captured !== generation.current) return;
        assign(saved.progress);
        setOlder(saved.older);
      }
      setReady(true);
    } catch (cause) {
      if (captured === generation.current) {
        if (scope && blocksAccount(cause)) assign(null);
        if (cause instanceof AccountError && cause.code === "history") setSyncState("history");
        setError(errorText(cause));
        setReady(true);
      }
    }
  }, [scope, identity, challenge, prices, catalog, assign, errorText]);
  useEffect(() => {
    if (!enabled) return;
    void restore();
    return () => {
      generation.current++;
    };
  }, [restore, enabled]);
  useEffect(() => {
    if (!scope || !ready || error) return;
    const run = () => void sync();
    run();
    window.addEventListener("online", run);
    window.addEventListener("focus", run);
    return () => {
      window.removeEventListener("online", run);
      window.removeEventListener("focus", run);
    };
  }, [scope, ready, error, sync]);
  const start = async (): Promise<boolean> => {
    if (action.current || !ready || error) return false;
    action.current = true;
    setBusy(true);
    const captured = generation.current;
    try {
      if (!currentProgress.current) {
        const next = scope
          ? (await startAccountAttempt(scope)).attempt.progress
          : newProgress(identity);
        if (!scope) await writeProgress(next, null);
        if (captured !== generation.current) return false;
        assign(next);
      }
      return captured === generation.current;
    } catch (cause) {
      if (captured === generation.current) setError(errorText(cause));
      return false;
    } finally {
      action.current = false;
      if (captured === generation.current) setBusy(false);
    }
  };
  const commit = async (
    next: ChallengeProgress,
    previous: ChallengeProgress,
    durationMs: number,
  ) => {
    const captured = generation.current;
    if (action.current || !sameRevision(currentProgress.current, previous))
      throw new Error("challenge.changed");
    action.current = true;
    try {
      if (scope) await commitAccountProgress(scope, previous, next, durationMs);
      else await writeProgress(next, previous);
      if (captured !== generation.current || !sameRevision(currentProgress.current, previous))
        throw new Error("challenge.changed");
      assign(next);
      if (scope) setSyncState("pending");
    } finally {
      action.current = false;
    }
    if (scope) void sync();
  };
  const restart = async (): Promise<boolean> => {
    if (action.current) return false;
    action.current = true;
    setBusy(true);
    const captured = ++generation.current;
    try {
      const next = scope
        ? (await startAccountAttempt(scope)).attempt.progress
        : await restartProgress(identity);
      if (captured !== generation.current) return false;
      assign(next);
      setError("");
      setReady(true);
      setSyncState("pending");
      return true;
    } catch (cause) {
      if (captured === generation.current) setError(errorText(cause));
      return false;
    } finally {
      action.current = false;
      if (captured === generation.current) setBusy(false);
    }
  };
  return { progress, ready, older, error, busy, syncState, start, commit, restart, restore, sync };
}
