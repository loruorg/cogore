import type { ChallengeIdentity } from "../features/challenges/progress";
import { localDB } from "./local";

/** The page and its sign-in flow must use the same built content identity. */
export function currentChallengeIdentity(): ChallengeIdentity | null {
  const content = document.querySelector<HTMLMetaElement>(
    'meta[name="cogore-challenge-identity"]',
  )?.content;
  if (!content) return null;
  const value: unknown = JSON.parse(content);
  if (
    !value ||
    typeof value !== "object" ||
    !("challengeId" in value) ||
    value.challengeId !== "work-queue" ||
    !("contentVersion" in value) ||
    typeof value.contentVersion !== "string" ||
    !value.contentVersion ||
    !("simVersion" in value) ||
    typeof value.simVersion !== "string" ||
    !value.simVersion
  )
    throw new Error("challenge.invalidProgress");
  return {
    challengeId: value.challengeId,
    contentVersion: value.contentVersion,
    simVersion: value.simVersion,
  };
}

export async function hasGuestProgressToChoose(): Promise<boolean> {
  if (await (await localDB()).count("progress")) return true;
  const identity = currentChallengeIdentity();
  if (!identity) return false;
  const { hasGuestChallengeProgress } = await import("../features/challenges/account/consent");
  return hasGuestChallengeProgress(identity);
}

/** Called by finishSignIn while its existing completion lock and hold are active. */
export async function recordChallengeChoiceLocked(ownerId: string, keep: boolean) {
  const identity = currentChallengeIdentity();
  if (!identity) return;
  const { setGuestChallengeChoiceLocked } = await import("../features/challenges/account/consent");
  await setGuestChallengeChoiceLocked(ownerId, keep, identity);
}
