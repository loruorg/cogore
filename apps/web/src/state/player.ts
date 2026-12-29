import { useSyncExternalStore } from "react";
import { getPlayer, signInCompletionSnapshot, subscribePlayer } from "./player-store";

export {
  finishSignIn,
  getPlayer,
  holdSignInCompletion,
  loadPlayer,
  setPlayer,
  signOut,
} from "./player-store";

export function usePlayer() {
  return useSyncExternalStore(subscribePlayer, getPlayer, () => null);
}
export function useSignInCompletion() {
  return useSyncExternalStore(subscribePlayer, signInCompletionSnapshot, () => false);
}
