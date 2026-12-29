import { type DBSchema, openDB } from "idb";
import type { ChallengeProgress } from "../progress";
import type { AccountAttempt, ActiveAttempt, Envelope, GuestConsent } from "./types";

export interface ChallengeDatabase extends DBSchema {
  progress: { key: string; value: ChallengeProgress; indexes: { challenge: string } };
  accountAttempts: { key: string; value: AccountAttempt };
  accountActive: { key: string; value: ActiveAttempt };
  envelopes: {
    key: string;
    value: Envelope;
    indexes: { ready: [string, string, string, number]; attempt: [string, string, number] };
  };
  guestConsent: { key: string; value: GuestConsent };
}
/** The shared guest database opener must use this version too. Old rows stay intact. */
export function openChallengeDB() {
  return openDB<ChallengeDatabase>("cogore-challenges", 2, {
    upgrade(db, oldVersion) {
      if (oldVersion < 1) db.createObjectStore("progress").createIndex("challenge", "challengeId");
      if (oldVersion < 2) {
        db.createObjectStore("accountAttempts");
        db.createObjectStore("accountActive");
        db.createObjectStore("guestConsent");
        const envelopes = db.createObjectStore("envelopes", { keyPath: "id" });
        envelopes.createIndex("ready", ["ownerId", "status", "attemptKey", "ordinal"]);
        envelopes.createIndex("attempt", ["ownerId", "attemptKey", "ordinal"], { unique: true });
      }
    },
    blocking(_current, _next, event) {
      (event.target as IDBDatabase | null)?.close();
    },
  });
}
