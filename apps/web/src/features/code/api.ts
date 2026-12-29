import * as v from "valibot";
import { ApiError, api, apiOrigin, result } from "../../lib/api";
import { guest } from "../../state/local";
import { CreatedSchema, type CreatedSession, type Level } from "./session";

/*
 * Code practice sessions (`/v1/code/sessions`). Guests use practice too: each call sends
 * the guest id of this device, and the API lets only that guest (or the signed-in owner)
 * use the session.
 */
type Client = typeof api;

const guestHeader = async () => ({ "X-Cogore-Guest": (await guest()).id });
const mutationHeader = async () => ({ "X-Cogore-CSRF": "1", ...(await guestHeader()) });

/** A 503 on create: no model, or the daily review budget is used up. Use self-review. */
export const isClosed = (error: unknown) => error instanceof ApiError && error.status === 503;

export async function createSession(
  body: { problemId: string; level: Level; language: string },
  client: Client = api,
): Promise<CreatedSession> {
  const created = result(
    await client.POST("/v1/code/sessions", { params: { header: await mutationHeader() }, body }),
  );
  // The id and token go into a shell command: check them before the page shows them.
  const parsed = v.safeParse(CreatedSchema, created);
  if (!parsed.success) throw new ApiError(502, "The server sent an answer that is not valid.");
  return parsed.output;
}

export async function readSession(id: string, client: Client = api) {
  return result(
    await client.GET("/v1/code/sessions/{id}", {
      params: { path: { id }, header: await guestHeader() },
    }),
  );
}

export async function sendDebrief(
  id: string,
  answers: { id: string; answer: string }[],
  client: Client = api,
) {
  return result(
    await client.POST("/v1/code/sessions/{id}/debrief", {
      params: { path: { id }, header: await mutationHeader() },
      body: { answers },
    }),
  );
}

/** Deletes the session on the server: its code, answers and feedback. Gone is fine too. */
export async function deleteSession(id: string, client: Client = api) {
  try {
    result(
      await client.DELETE("/v1/code/sessions/{id}", {
        params: { path: { id }, header: await mutationHeader() },
      }),
    );
  } catch (error) {
    if (!(error instanceof ApiError && error.status === 404)) throw error;
  }
}

/**
 * The upload commands of a session. The scripts come from this site (`origin`); the third
 * argument is the API origin of this build, so staging and local builds never upload to
 * production. Each argument is in single quotes: the schema allows no quote in them.
 */
export function uploadCommands(
  origin: string,
  session: Pick<CreatedSession, "sessionId" | "uploadToken">,
  apiBase = apiOrigin,
) {
  const args = [session.sessionId, session.uploadToken, apiBase].map((arg) => `'${arg}'`).join(" ");
  return {
    unix: `curl -fsSL ${origin}/code/submit.sh | sh -s -- ${args}`,
    windows: `& ([scriptblock]::Create((irm ${origin}/code/submit.ps1))) ${args}`,
  };
}
