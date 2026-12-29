import { completionIsHeld } from "../../../state/signin-completion";
import type { ChallengeIdentity } from "../progress";
import { accountStore } from "./store";
import { AccountError } from "./types";

export async function hasGuestChallengeProgress(identity: ChallengeIdentity): Promise<boolean> {
  const saved = await accountStore.guest(identity);
  return saved !== null;
}
/** Caller holds withSignInLock and has checked /v1/me. Never acquire it twice. */
export async function setGuestChallengeChoiceLocked(
  ownerId: string,
  keep: boolean,
  identity: ChallengeIdentity,
): Promise<void> {
  if (!(await completionIsHeld())) throw new AccountError("held");
  const saved = await accountStore.guest(identity);
  if (
    !saved ||
    !/^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$/u.test(saved.attemptId)
  )
    return;
  await accountStore.setConsent({ ownerId, attemptId: saved.attemptId, allowed: keep });
}
