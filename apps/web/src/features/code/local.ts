import * as v from "valibot";
import { CreatedSchema, FeedbackSchema, LEVELS, QuestionSchema } from "./session";

/**
 * Code practice state on this device: the problems marked read and the open practice
 * session of each problem, so a reload resumes it. Nothing leaves the device.
 */
type Store = Pick<Storage, "getItem" | "setItem" | "removeItem">;

const READ_KEY = "cogore:code-read";
const sessionKey = (problemId: string) => `cogore:code-session:${problemId}`;

function storage(): Store | undefined {
  try {
    return globalThis.localStorage;
  } catch {
    return undefined;
  }
}

function readJson(store: Store | undefined, key: string): unknown {
  try {
    return JSON.parse(store?.getItem(key) ?? "null");
  } catch {
    return null;
  }
}

function write(store: Store | undefined, key: string, value: unknown) {
  try {
    if (value === null) store?.removeItem(key);
    else store?.setItem(key, JSON.stringify(value));
  } catch {
    // Private mode or a full disk: the state stays for this page only.
  }
}

const ReadSchema = v.array(v.string());

export function markedRead(store = storage()): Set<string> {
  const value = v.safeParse(ReadSchema, readJson(store, READ_KEY));
  return new Set(value.success ? value.output : []);
}

export function setRead(problemId: string, read: boolean, store = storage()): Set<string> {
  const ids = markedRead(store);
  if (read) ids.add(problemId);
  else ids.delete(problemId);
  write(store, READ_KEY, ids.size ? [...ids].sort() : null);
  return ids;
}

const SavedSessionSchema = v.object({
  ...CreatedSchema.entries,
  level: v.picklist(LEVELS),
  language: v.pipe(v.string(), v.nonEmpty()),
  /** The feedback of a finished session and its questions, so a reload needs no network. */
  feedback: v.optional(FeedbackSchema),
  questions: v.optional(v.array(QuestionSchema)),
});
export type SavedSession = v.InferOutput<typeof SavedSessionSchema>;

/**
 * The saved session of a problem. An unreadable one, or an expired one with no feedback,
 * is removed.
 */
export function savedSession(
  problemId: string,
  now = Date.now(),
  store = storage(),
): SavedSession | null {
  const value = v.safeParse(SavedSessionSchema, readJson(store, sessionKey(problemId)));
  if (value.success && (value.output.feedback || Date.parse(value.output.expiresAt) > now))
    return value.output;
  if (store?.getItem(sessionKey(problemId)) != null) write(store, sessionKey(problemId), null);
  return null;
}

export function saveSession(problemId: string, session: SavedSession | null, store = storage()) {
  write(store, sessionKey(problemId), session);
}
