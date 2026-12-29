import { localDB } from "../../../state/local";
import { completionIsHeld, withSignInLock } from "../../../state/signin-completion";
import { type ChallengeProgress, newProgress, validateProgress } from "../progress";
import { recheckProgress } from "../restore";
import { checkEnvelope, checkTransition, makeEnvelopes } from "./envelopes";
import { checkReplay, fromReplays, mergeProgress } from "./replay";
import { type AccountStore, accountStore, fence } from "./store";
import { type AccountTransport, accountTransport, TransportError } from "./transport";
import { AccountError, type AccountView, equal, type Scope } from "./types";

export interface AccountGuard {
  lock<T>(action: () => Promise<T>): Promise<T>;
  owner(ownerId: string): Promise<void>;
}
export interface Dependencies {
  store: AccountStore;
  transport: AccountTransport;
  guard: AccountGuard;
  verify(progress: ChallengeProgress, scope: Scope): Promise<void>;
  deadline(milliseconds: number): AbortSignal;
}
const defaults: Dependencies = {
  store: accountStore,
  transport: accountTransport,
  guard: {
    lock(action) {
      if (!navigator.locks) return Promise.reject(new AccountError("unavailable"));
      return withSignInLock(action);
    },
    async owner(ownerId) {
      if (await completionIsHeld()) throw new AccountError("held");
      if ((await (await localDB()).get("boardState", "account")) !== ownerId)
        throw new AccountError("changed");
    },
  },
  async verify(progress, scope) {
    await recheckProgress(progress, scope.challenge, scope.prices, undefined, scope.catalog);
  },
  deadline: (milliseconds) => AbortSignal.timeout(milliseconds),
};
function validSummary(value: Awaited<ReturnType<AccountTransport["progress"]>>): boolean {
  if (
    !value ||
    typeof value !== "object" ||
    Array.isArray(value) ||
    typeof value.current !== "boolean" ||
    typeof value.challengeId !== "string" ||
    typeof value.contentVersion !== "string" ||
    typeof value.simVersion !== "string" ||
    typeof value.attemptId !== "string" ||
    !/^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$/u.test(value.attemptId) ||
    !Array.isArray(value.stages) ||
    value.stages.length > 6 ||
    value.nextStage !== value.stages.length
  )
    return false;
  const run = (row: unknown): row is { runId: string; inputHash: string; stars: number } => {
    if (!row || typeof row !== "object" || Array.isArray(row)) return false;
    const item = row as Record<string, unknown>;
    return (
      typeof item.runId === "string" &&
      item.runId.length > 0 &&
      item.runId.length <= 128 &&
      typeof item.inputHash === "string" &&
      /^[a-f0-9]{64}$/u.test(item.inputHash) &&
      typeof item.stars === "number" &&
      Number.isInteger(item.stars) &&
      item.stars >= 0 &&
      item.stars <= 3
    );
  };
  if (
    !value.stages.every(
      (stage) =>
        run(stage) &&
        typeof stage.stageId === "string" &&
        stage.stars >= 1 &&
        Number.isInteger(stage.hintTier) &&
        stage.hintTier >= 0 &&
        stage.hintTier <= 3,
    )
  )
    return false;
  return (
    value.finalResult == null ||
    (run(value.finalResult) &&
      typeof value.finalResult.passed === "boolean" &&
      value.stages.length === 6)
  );
}
export function createAccountService(overrides: Partial<Dependencies> = {}) {
  const deps = { ...defaults, ...overrides },
    { store, guard, transport } = deps;
  async function verified(scope: Scope, progress: ChallengeProgress) {
    try {
      validateProgress(progress, scope.identity, scope.challenge);
    } catch {
      throw new AccountError("invalid");
    }
    try {
      await deps.verify(progress, scope);
    } catch (error) {
      if (error instanceof AccountError) throw error;
      throw new AccountError(
        error instanceof Error && error.message === "challenge.invalidProgress"
          ? "invalid"
          : "unavailable",
      );
    }
  }
  async function owner(scope: Scope, signal: AbortSignal) {
    await guard.owner(scope.ownerId);
    if ((await transport.owner(signal)) !== scope.ownerId) throw new AccountError("changed");
    await guard.owner(scope.ownerId);
  }
  async function read(scope: Scope): Promise<AccountView | null> {
    const saved = await guard.lock(async () => {
      await guard.owner(scope.ownerId);
      const current = await store.view(scope);
      if (current?.attempt.historical) throw new AccountError("history");
      return current;
    });
    if (!saved) return null;
    await verified(scope, saved.attempt.progress);
    return guard.lock(async () => {
      await guard.owner(scope.ownerId);
      const current = await store.view(scope);
      if (!equal(fence(current), fence(saved))) throw new AccountError("changed");
      if (current?.attempt.historical) throw new AccountError("history");
      return current;
    });
  }
  async function start(scope: Scope): Promise<AccountView> {
    return guard.lock(async () => {
      await guard.owner(scope.ownerId);
      return store.save(scope, newProgress(scope.identity), fence(await store.view(scope)), []);
    });
  }
  async function adopt(scope: Scope): Promise<AccountView | null> {
    const guest = await store.guest(scope.identity);
    if (!guest) return null;
    const consent = await store.consent(scope.ownerId, guest.attemptId);
    if (
      !consent?.allowed ||
      consent.ownerId !== scope.ownerId ||
      consent.attemptId !== guest.attemptId
    )
      return null;
    await verified(scope, guest);
    return guard.lock(async () => {
      await guard.owner(scope.ownerId);
      const current = await store.view(scope);
      if (current?.attempt.historical) throw new AccountError("history");
      if (current) return current;
      const live = await store.consent(scope.ownerId, guest.attemptId);
      if (!equal(live, consent) || !equal(await store.guest(scope.identity), guest))
        throw new AccountError("changed");
      return store.save(
        scope,
        guest,
        fence(null),
        makeEnvelopes(scope, guest, 0),
        undefined,
        guest.attemptId,
      );
    });
  }
  async function commit(
    scope: Scope,
    previous: ChallengeProgress,
    next: ChallengeProgress,
    durationMs: number,
  ): Promise<AccountView> {
    checkTransition(previous, next);
    await verified(scope, next);
    const envelopes = makeEnvelopes(scope, next, durationMs);
    return guard.lock(async () => {
      await guard.owner(scope.ownerId);
      const current = await store.view(scope);
      if (current?.attempt.historical) throw new AccountError("history");
      if (!current || !equal(current.attempt.progress, previous)) throw new AccountError("changed");
      return store.save(scope, next, fence(current), envelopes);
    });
  }
  async function flush(scope: Scope): Promise<"synced" | "pending" | "rejected" | "history"> {
    let selected: string | undefined;
    let recovered = false;
    for (let count = 0; count < 7; count++) {
      const result = await guard.lock(async () => {
        const signal = deps.deadline(30_000);
        try {
          await owner(scope, signal);
          const current = await store.view(scope);
          if (!current) return "synced" as const;
          if (current.attempt.historical) return "history" as const;
          selected ??= current.active.attemptId;
          if (selected !== current.active.attemptId) return "pending" as const;
          const rows = await store.pending(scope, current.attempt);
          for (const row of rows) {
            try {
              checkEnvelope(scope, current.attempt.progress, row);
            } catch {
              await store.reject(row, "rejected");
              return "rejected" as const;
            }
          }
          if (rows.some((row) => row.status === "historical")) return "history" as const;
          if (rows.some((row) => row.status === "rejected" || row.status === "blocked"))
            return "rejected" as const;
          const envelope = rows.find((row) => row.status === "waiting");
          if (!envelope) return "synced" as const;
          if (current.attempt.guestAttemptId) {
            const consent = await store.consent(scope.ownerId, current.attempt.guestAttemptId);
            if (
              !consent?.allowed ||
              consent.ownerId !== scope.ownerId ||
              consent.attemptId !== current.active.attemptId
            )
              return "rejected" as const;
          }
          if (
            envelope.ordinal > 1 &&
            !current.attempt.receipts.some((row) => row.ordinal === envelope.ordinal - 1)
          )
            return "pending" as const;
          try {
            const response = await transport.submit(envelope, signal);
            if (response.verified !== true || !equal(response.report, envelope.body.clientReport))
              throw new AccountError("invalid");
            const replay = await transport.replay(response.id, signal);
            const receipt = checkReplay(scope, replay, envelope, response.id);
            await guard.owner(scope.ownerId);
            await store.accept(envelope, receipt);
            return "more" as const;
          } catch (error) {
            if (error instanceof AccountError && error.code === "history") {
              await guard.owner(scope.ownerId);
              await store.markHistorical(scope, fence(current));
              return "history" as const;
            }
            if (error instanceof AccountError && error.code === "invalid") {
              await guard.owner(scope.ownerId);
              await store.reject(envelope, "rejected");
              return "rejected" as const;
            }
            if (
              error instanceof TransportError &&
              error.status >= 400 &&
              error.status < 500 &&
              error.status !== 401 &&
              error.status !== 408 &&
              error.status !== 429
            ) {
              if (error.code === "challenge.changed") return "hydrate" as const;
              const kind = error.code === "challenge.version" ? "historical" : "rejected";
              await guard.owner(scope.ownerId);
              if (kind === "historical") await store.markHistorical(scope, fence(current));
              else await store.reject(envelope, kind);
              return kind === "historical" ? ("history" as const) : ("rejected" as const);
            }
            throw error;
          }
        } catch (error) {
          if (
            error instanceof AccountError ||
            (error instanceof TransportError && error.status === 401)
          )
            throw error;
          return "pending" as const;
        }
      });
      if (result === "hydrate") {
        if (recovered) return "pending";
        recovered = true;
        await hydrate(scope);
      } else if (result !== "more") return result;
    }
    return guard.lock(async () => {
      await guard.owner(scope.ownerId);
      const current = await store.view(scope);
      if (!current || current.active.attemptId !== selected) return "pending";
      if (current.attempt.historical) return "history";
      return (await store.pending(scope, current.attempt)).length === 0 ? "synced" : "pending";
    });
  }
  async function hydrate(scope: Scope): Promise<AccountView | null> {
    const loaded = await guard.lock(async () => {
      const signal = deps.deadline(15_000);
      await owner(scope, signal);
      const previous = await store.view(scope);
      if (previous?.attempt.historical) throw new AccountError("history");
      let summary: Awaited<ReturnType<AccountTransport["progress"]>>;
      try {
        summary = await transport.progress(
          scope.identity.challengeId,
          previous?.active.attemptId,
          signal,
        );
      } catch (error) {
        if (previous && error instanceof TransportError && error.status === 404)
          return { previous, remote: null };
        throw error;
      }
      if (summary === null) return { previous, remote: null };
      if (!validSummary(summary)) throw new AccountError("invalid");
      if (
        summary.challengeId !== scope.identity.challengeId ||
        (previous &&
          (summary.attemptId !== previous.active.attemptId ||
            summary.contentVersion !== scope.identity.contentVersion ||
            summary.simVersion !== scope.identity.simVersion))
      )
        throw new AccountError("invalid");
      if (!summary.current) {
        if (previous) {
          await guard.owner(scope.ownerId);
          await store.markHistorical(scope, fence(previous));
        }
        throw new AccountError("history");
      }
      const ids = [
        ...summary.stages.map((stage) => stage.runId),
        ...(summary.finalResult ? [summary.finalResult.runId] : []),
      ];
      if (ids.length > 7 || new Set(ids).size !== ids.length) throw new AccountError("invalid");
      const rows = [];
      for (let index = 0; index < ids.length; index += 2)
        rows.push(
          ...(await Promise.all(
            ids.slice(index, index + 2).map((id) => transport.replay(id, signal)),
          )),
        );
      try {
        return { previous, remote: fromReplays(scope, summary, rows) };
      } catch (error) {
        if (previous && error instanceof AccountError && error.code === "history") {
          await guard.owner(scope.ownerId);
          await store.markHistorical(scope, fence(previous));
        }
        if (error instanceof AccountError) throw error;
        throw new AccountError("invalid");
      }
    });
    if (!loaded.remote) return read(scope);
    await verified(scope, loaded.remote.progress);
    const candidate = mergeProgress(
      scope,
      loaded.previous?.attempt.progress ?? null,
      loaded.remote.progress,
    );
    if (!equal(candidate, loaded.remote.progress)) await verified(scope, candidate);
    return guard.lock(async () => {
      await owner(scope, deps.deadline(5_000));
      const current = await store.view(scope);
      if (!equal(fence(current), fence(loaded.previous))) throw new AccountError("changed");
      if (current?.attempt.historical) throw new AccountError("history");
      return store.save(scope, candidate, fence(current), [], loaded.remote.receipts);
    });
  }
  return { read, start, adopt, commit, flush, hydrate };
}
