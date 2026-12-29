import {
  type BoardFile,
  type BoardMeta,
  exportDocument,
  openLocalBoard,
  roots,
} from "@cogore/board";
import type { BoardSnapshot } from "@cogore/schema";
import { localDB } from "../../state/local";
import { completionIsHeld, withSignInLock } from "../../state/signin-completion";
import type { AccountGuard } from "./account/service";
import { type AccountStore, accountStore, fence } from "./account/store";
import { AccountError, equal, type Scope } from "./account/types";
import { type ChallengeProgress, validateProgress } from "./progress";

interface Dependencies {
  store: Pick<AccountStore, "view" | "guest" | "consent">;
  guard: AccountGuard;
  open: typeof openLocalBoard;
}
const defaults: Dependencies = {
  store: accountStore,
  open: openLocalBoard,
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
};

/** Transfer a guest draft only when its owner first opens the current stage. */
export function createAccountDraft(overrides: Partial<Dependencies> = {}) {
  const { store, guard, open } = { ...defaults, ...overrides };
  return async (
    scope: Scope,
    progress: ChallengeProgress,
    stageId: string,
    initial: BoardSnapshot,
    metadata: Partial<BoardMeta>,
  ) => {
    validateProgress(progress, scope.identity, scope.challenge);
    const stage = scope.challenge.spec.stages[progress.stages.length];
    const level = stage && scope.challenge.stages[stage.id]?.spec;
    if (!stage || stage.id !== stageId || !level || progress.burnIn)
      throw new AccountError("invalid");
    return guard.lock(async () => {
      await guard.owner(scope.ownerId);
      const expected = await store.view(scope);
      if (expected?.attempt.historical) throw new AccountError("history");
      if (!expected || !equal(expected.attempt.progress, progress))
        throw new AccountError("changed");
      const checkCurrent = async () => {
        await guard.owner(scope.ownerId);
        const current = await store.view(scope);
        if (current?.attempt.historical) throw new AccountError("history");
        if (
          !current ||
          !equal(fence(current), fence(expected)) ||
          !equal(current.attempt.progress, progress) ||
          current.attempt.guestAttemptId !== expected.attempt.guestAttemptId ||
          current.attempt.guestDraftStage !== expected.attempt.guestDraftStage
        )
          throw new AccountError("changed");
      };
      const source = async (): Promise<BoardFile | undefined> => {
        if (expected.attempt.guestAttemptId !== progress.attemptId) return undefined;
        if (
          expected.attempt.guestDraftStage !== undefined &&
          expected.attempt.guestDraftStage !== progress.stages.length
        )
          return undefined;
        const guest = await store.guest(scope.identity);
        if (!guest || guest.attemptId !== progress.attemptId) throw new AccountError("changed");
        // Later stages start from the accepted account board, never an old guest draft.
        if (progress.stages.length > guest.stages.length) return undefined;
        if (!equal(guest, progress)) throw new AccountError("changed");
        const consent = await store.consent(scope.ownerId, progress.attemptId);
        if (
          !consent?.allowed ||
          consent.ownerId !== scope.ownerId ||
          consent.attemptId !== progress.attemptId
        )
          throw new AccountError("held");
        const local = await open(
          `challenge:${progress.contentVersion}:${progress.attemptId}:${stageId}`,
          undefined,
          {},
          false,
        );
        let file: BoardFile | undefined;
        try {
          const { meta, nodes, links } = roots(local.doc);
          if (meta.size || nodes.size || links.size) {
            file = exportDocument(local.doc);
            const hint = meta.has("hintTier") ? meta.get("hintTier") : 0;
            if (
              meta.get("schema") !== initial.schema ||
              meta.get("levelId") !== level.id ||
              meta.get("stageId") !== stageId ||
              meta.get("seed") !== level.seed ||
              meta.get("catalogVersion") !== initial.catalogVersion ||
              meta.get("priceTable") !== initial.priceTable ||
              typeof hint !== "number" ||
              !Number.isInteger(hint) ||
              hint < 0 ||
              hint > 3
            )
              throw new AccountError("invalid");
          }
        } finally {
          await local.destroy();
        }
        await checkCurrent();
        if (
          !equal(await store.guest(scope.identity), guest) ||
          !equal(await store.consent(scope.ownerId, progress.attemptId), consent)
        )
          throw new AccountError("changed");
        return file;
      };
      const local = await open(
        `challenge-account:${scope.ownerId}:${progress.contentVersion}:${progress.attemptId}:${stageId}`,
        initial,
        metadata,
        true,
        source,
      );
      try {
        await checkCurrent();
        return local;
      } catch (error) {
        await local.destroy();
        throw error;
      }
    });
  };
}

export const openAccountDraft = createAccountDraft();
