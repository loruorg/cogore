import type { ApiTypes } from "../../lib/api";
import { queueRun } from "../../state/outbox";
import { getPlayer } from "../../state/player-store";

/** Capture before native work. A later sign-in cannot claim this submission. */
export function beginPlayUpload() {
  const ownerId = getPlayer()?.id;
  return async (body: ApiTypes["RunRequest"], attemptId: string) => {
    if (!ownerId || getPlayer()?.id !== ownerId) return null;
    return queueRun(ownerId, body, attemptId);
  };
}
