import type { MessageKey } from "@cogore/i18n";

/** One step of a guided level. "add" is done when the player adds a part; "run" after Run. */
export interface TutorialStep {
  id: "add" | "run";
  text: MessageKey;
}

/** A guided level: a coach card with numbered steps over the board. */
export interface Tutorial {
  /** The one-line objective of the mission card. */
  objective: MessageKey;
  /** The trace that glows until the player adds the part. */
  trace: string;
  steps: readonly TutorialStep[];
}

/** Levels that opt in to the guide, by level id. */
export const tutorials: Readonly<Record<string, Tutorial>> = {
  "signal-01": {
    objective: "play.objective.cacheFirst",
    trace: "api-db",
    steps: [
      { id: "add", text: "play.coach.placeCache" },
      { id: "run", text: "play.coach.runNow" },
    ],
  },
};

const storeKey = (id: string) => `cogore.tutorial.${id}`;

/** True when the player skipped the guide or won the level with it. */
export function tutorialDone(id: string): boolean {
  try {
    return localStorage.getItem(storeKey(id)) === "done";
  } catch {
    return false;
  }
}

/** The guide of this level does not show again on this device. */
export function finishTutorial(id: string): void {
  try {
    localStorage.setItem(storeKey(id), "done");
  } catch {
    // Private mode: the guide shows again next time.
  }
}
