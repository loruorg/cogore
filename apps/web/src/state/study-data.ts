import { studyChanged, studyOwner } from "./study";
import { type Row, studyDb } from "./study-db";

/** Everything the learner has on this device, for download, move and deletion. */
export interface StudyExport {
  format: "cogore-study";
  version: 1;
  exportedAt: string;
  rows: Pick<Row, "kind" | "key" | "value" | "updatedAt">[];
}
export async function exportStudy(): Promise<StudyExport> {
  const rows = await (await studyDb()).all(studyOwner());
  return {
    format: "cogore-study",
    version: 1,
    exportedAt: new Date().toISOString(),
    rows: rows
      .filter((row) => !row.deleted && row.key !== "sync" && row.key !== "compact")
      .map(({ kind, key, value, updatedAt }) => ({ kind, key, value, updatedAt })),
  };
}
/** Deletes the study data of the current guest or account. For an account also on the server. */
export async function deleteStudy() {
  const owner = studyOwner();
  if (owner) await (await import("./study-sync")).deleteAccountStudy();
  await (await studyDb()).clear(owner);
  dropOpenRounds(owner);
  await studyChanged();
}

/** Open interview rounds (with their notes) and the drill clock are in web storage. */
function dropOpenRounds(owner: string) {
  try {
    sessionStorage.removeItem(`cogore:${owner}:interview-day`);
  } catch {
    // With no sessionStorage there is nothing to delete.
  }
  try {
    for (const key of Object.keys(localStorage))
      if (key.startsWith("cogore:interview-round:") || key === "cogore:drill-clock")
        localStorage.removeItem(key);
  } catch {
    // With no localStorage there is nothing to delete.
  }
}

/** True when an account is in use and this device has study data from before the sign-in. */
export async function hasGuestStudy(): Promise<boolean> {
  if (!studyOwner()) return false;
  return (await (await studyDb()).all("")).some((row) => !row.deleted && row.kind !== "local");
}
/**
 * Moves the guest data into the account. It reads the account first, so that a later change
 * there wins. The moved rows get the time of this choice: an earlier "delete all" of the
 * account must not delete them. False when the account did not answer: nothing moved.
 */
export async function claimGuestStudy(now = Date.now()): Promise<boolean> {
  const owner = studyOwner();
  if (!owner) return false;
  const { syncStudy } = await import("./study-sync");
  if ((await syncStudy()) === "failed") return false;
  const db = await studyDb();
  const rows = (await db.all("")).filter(
    (row) => !row.deleted && row.key !== "sync" && row.key !== "compact",
  );
  const updatedAt = new Date(now).toISOString();
  await db.merge(
    rows.map((row): Row => ({ ...row, owner, pending: row.kind === "local" ? 0 : 1 })),
    (stored, row) =>
      stored && !stored.deleted && stored.updatedAt >= row.updatedAt ? null : { ...row, updatedAt },
  );
  await db.clear("");
  await studyChanged();
  return true;
}
