import { dayOf } from "@cogore/study/game";
import { reward } from "../../../state/game";
import { studyOwner } from "../../../state/study";
import { type Row, studyDb } from "../../../state/study-db";

/** One date per lab keeps independent completions separate when two devices sync. */
export function completion(id: string, day: string, row?: Pick<Row, "deleted" | "value">) {
  const saved = row?.value;
  if (!row?.deleted && saved && typeof saved === "object" && "day" in saved && saved.day === day)
    return;
  return { kind: "setting", key: `lab:${id}`, value: { day } } as const;
}

let pending = Promise.resolve();
export async function finishLab(id: string) {
  const save = async () => {
    const db = await studyDb();
    const saved = await db.get(studyOwner(), "setting", `lab:${id}`);
    const change = completion(id, dayOf(Date.now()), saved);
    if (change) await reward({ act: "lab" }, [change]);
  };
  // Hold the lock across both the read and the game write if two tabs finish together.
  if (globalThis.navigator?.locks) await navigator.locks.request("cogore:labs", save);
  else {
    const next = pending.then(save);
    pending = next.catch(() => {});
    await next;
  }
}
