import type { components } from "@cogore/api-client";
import type { CatalogDefaults } from "@cogore/board/canonical";
import type { BuiltChallenge, PartSpec, PriceTable } from "@cogore/schema";

type ApiTypes = components["schemas"];

import type { ChallengeIdentity, ChallengeProgress } from "../progress";

export interface Scope {
  ownerId: string;
  identity: ChallengeIdentity;
  challenge: BuiltChallenge;
  prices: Record<string, PriceTable>;
  defaults: CatalogDefaults;
  catalog?: PartSpec[];
}
export interface Receipt {
  ordinal: number;
  runId: string;
  inputHash: string;
}
export interface AccountAttempt {
  ownerId: string;
  guestAttemptId: string | null;
  guestDraftStage?: number | null;
  historical: boolean;
  progress: ChallengeProgress;
  receipts: Receipt[];
}
export interface ActiveAttempt {
  ownerId: string;
  attemptId: string;
  generation: string;
}
export interface Envelope {
  id: string;
  ownerId: string;
  attemptKey: string;
  ordinal: number;
  status: "waiting" | "rejected" | "blocked" | "historical";
  inputHash: string;
  contentVersion: string;
  attemptId: string;
  body: ApiTypes["RunRequest"];
  error?: string;
}
export interface GuestConsent {
  ownerId: string;
  attemptId: string;
  allowed: boolean;
}
export interface AccountView {
  active: ActiveAttempt;
  attempt: AccountAttempt;
}
export interface Fence {
  active: ActiveAttempt | null;
  revision: number | null;
}
export class AccountError extends Error {
  constructor(public readonly code: "changed" | "held" | "unavailable" | "history" | "invalid") {
    super(
      `challenge.${code === "history" ? "syncHistory" : code === "held" ? "unavailable" : code === "invalid" ? "invalidProgress" : code}`,
    );
  }
}
export const identityKey = (identity: ChallengeIdentity) =>
  JSON.stringify([identity.challengeId, identity.contentVersion, identity.simVersion]);
export const activeKey = (ownerId: string, identity: ChallengeIdentity) =>
  JSON.stringify([ownerId, identity.challengeId, identity.contentVersion, identity.simVersion]);
export const attemptKey = (ownerId: string, progress: ChallengeIdentity & { attemptId: string }) =>
  JSON.stringify([
    ownerId,
    progress.challengeId,
    progress.contentVersion,
    progress.simVersion,
    progress.attemptId,
  ]);
export const consentKey = (ownerId: string, attemptId: string) =>
  JSON.stringify([ownerId, attemptId]);
export function equal(left: unknown, right: unknown): boolean {
  const encode = (value: unknown) =>
    JSON.stringify(value, (_key, item: unknown) =>
      item !== null && typeof item === "object" && !Array.isArray(item)
        ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => a.localeCompare(b)))
        : item,
    );
  return encode(left) === encode(right);
}
