import type { SavedSession } from "./local";
import type { Feedback, Question, Session } from "./session";

/**
 * The state of the practice wizard. Each phase holds only the data it can show, so a
 * phase with no session or feedback cannot show one.
 */
export type Phase =
  | { kind: "setup" }
  | { kind: "how" }
  | { kind: "consent" }
  | { kind: "upload"; session: SavedSession; received: boolean }
  | { kind: "questions"; session: SavedSession; questions: Question[] }
  | { kind: "grading"; session: SavedSession }
  | { kind: "feedback"; session: SavedSession; feedback: Feedback; questions: Question[] }
  | { kind: "stopped"; reason: "failed" | "expired" | "closed" };

export const STEPS = ["setup", "how", "upload", "questions", "feedback"] as const;
export type Step = (typeof STEPS)[number];

/** The wizard step of a phase. A stopped session stays on the upload step. */
export function stepOf(phase: Phase): Step {
  switch (phase.kind) {
    case "setup":
    case "how":
      return phase.kind;
    case "consent":
    case "upload":
    case "stopped":
      return "upload";
    case "questions":
    case "grading":
      return "questions";
    case "feedback":
      return "feedback";
  }
}

/** The phase that a server status gives. A finished session carries its feedback. */
export function phaseOf(state: Session, session: SavedSession): Phase {
  switch (state.status) {
    case "open":
    case "received":
      return { kind: "upload", session, received: state.status === "received" };
    case "debrief":
      return state.debrief?.length
        ? { kind: "questions", session, questions: state.debrief }
        : { kind: "grading", session };
    case "grading":
      return { kind: "grading", session };
    case "done":
      return state.feedback
        ? {
            kind: "feedback",
            session: { ...session, feedback: state.feedback, questions: state.debrief ?? [] },
            feedback: state.feedback,
            questions: state.debrief ?? [],
          }
        : { kind: "grading", session };
    case "failed":
      // The daily budget or the player's daily sessions are used up: grading is closed.
      return {
        kind: "stopped",
        reason: state.error === "budget" || state.error === "limit" ? "closed" : "failed",
      };
    case "expired":
      return { kind: "stopped", reason: "expired" };
  }
}

/** The phase of a saved session before the first status read. */
export function resumePhase(session: SavedSession): Phase {
  return session.feedback
    ? {
        kind: "feedback",
        session,
        feedback: session.feedback,
        questions: session.questions ?? [],
      }
    : { kind: "upload", session, received: false };
}

/** Phases that wait for the server. */
export const polls = (phase: Phase) => phase.kind === "upload" || phase.kind === "grading";
