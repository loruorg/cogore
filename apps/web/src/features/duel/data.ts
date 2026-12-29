import type { ApiTypes } from "../../lib/api";

export type Duel = ApiTypes["Duel"];
export type DuelPlayer = ApiTypes["DuelPlayer"];
export type Outcome = "won" | "lost" | "draw" | "cancelled" | "pending";

/** The result from one player's side. The server decides the winner. */
export function outcomeOf(duel: Duel, me: string): Outcome {
  if (duel.status === "cancelled") return "cancelled";
  if (duel.status !== "finished") return "pending";
  if (!duel.winnerId) return "draw";
  return duel.winnerId === me ? "won" : "lost";
}

/** The signed-in player first, then the opponent. */
export function sides(duel: Duel, me: string): { mine?: DuelPlayer; other?: DuelPlayer } {
  return {
    mine: duel.players.find((player) => player.userId === me),
    other: duel.players.find((player) => player.userId !== me),
  };
}

export function ratingChange(player: DuelPlayer | undefined) {
  if (!player || player.ratingAfter === null || player.ratingAfter === undefined) return null;
  const before = Math.round(player.ratingBefore),
    after = Math.round(player.ratingAfter);
  return { before, after, delta: after - before };
}

/** "+12", "-8" or "0", with a plain hyphen-minus. */
export function signed(value: number): string {
  return value > 0 ? `+${value}` : String(value);
}

/** The newest rating in the player's history (newest first), or null before the first duel. */
export function currentRating(history: readonly Duel[], me: string): number | null {
  for (const duel of history) {
    const player = duel.players.find((item) => item.userId === me);
    if (!player) continue;
    if (duel.status === "finished" && typeof player.ratingAfter === "number")
      return Math.round(player.ratingAfter);
    if (duel.status !== "cancelled") return Math.round(player.ratingBefore);
  }
  return null;
}

/** A duel that is still open (after a reload, the player can go back to it). */
export function openDuel(history: readonly Duel[]): Duel | undefined {
  return history.find((duel) => duel.status === "building" || duel.status === "judging");
}

/** Whole seconds left on the shared clock. `offset` is server time minus device time. */
export function secondsLeft(endsAt: string | null | undefined, offset: number, now = Date.now()) {
  const end = endsAt ? Date.parse(endsAt) : Number.NaN;
  if (!Number.isFinite(end)) return null;
  return Math.max(0, Math.ceil((end - (now + offset)) / 1000));
}

export function clockText(seconds: number): string {
  const minutes = Math.floor(seconds / 60);
  return `${minutes}:${String(seconds % 60).padStart(2, "0")}`;
}

/** Server minus device time, from a fresh server timestamp. */
export function clockOffset(serverTime: string | null | undefined, now = Date.now()): number {
  const server = serverTime ? Date.parse(serverTime) : Number.NaN;
  return Number.isFinite(server) ? server - now : 0;
}

/** The last board of a build replay: the board that the server judged. */
export function finalBoard(replay: ApiTypes["GhostReplay"] | undefined) {
  return replay?.frames.at(-1)?.board ?? null;
}
