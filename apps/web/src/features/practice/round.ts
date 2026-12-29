import { studyOwner } from "../../state/study";

type Round = "drills" | "spoken";
const key = (round: Round) => `cogore:${studyOwner()}:${round}:${location.search}`;

/** Only reloads in the same tab resume a round. A new visit opens the setup form. */
export function readRound<T>(round: Round): T | undefined {
  try {
    const navigation = performance.getEntriesByType("navigation")[0] as
      | PerformanceNavigationTiming
      | undefined;
    if (navigation?.type !== "reload") return;
    const data = sessionStorage.getItem(key(round));
    if (data) return JSON.parse(data) as T;
  } catch {
    // With storage disabled, a reload starts a new round.
  }
}
export function keepRound(round: Round, state?: unknown) {
  try {
    if (state) sessionStorage.setItem(key(round), JSON.stringify(state));
    else sessionStorage.removeItem(key(round));
  } catch {
    // Answers still go to the study log when the tab cannot keep its place.
  }
}
