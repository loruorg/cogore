import type { ApiTypes } from "../../../lib/api";
import { api } from "../../../lib/api";
import type { Envelope } from "./types";

export class TransportError extends Error {
  constructor(
    public readonly status: number,
    public readonly code: string,
  ) {
    super(code);
  }
}
export interface AccountTransport {
  owner(signal: AbortSignal): Promise<string>;
  progress(
    challenge: string,
    attempt: string | undefined,
    signal: AbortSignal,
  ): Promise<ApiTypes["ChallengeProgress"] | null>;
  replay(run: string, signal: AbortSignal): Promise<ApiTypes["ChallengeReplay"]>;
  submit(envelope: Envelope, signal: AbortSignal): Promise<ApiTypes["RunResponse"]>;
}
function unpack<T>(response: { data?: T; error?: ApiTypes["Problem"]; response: Response }): T {
  if (!response.response.ok)
    throw new TransportError(response.response.status, response.error?.code ?? "request.failed");
  return response.data as T;
}
export const accountTransport: AccountTransport = {
  async owner(signal) {
    return unpack(await api.GET("/v1/me", { signal })).id;
  },
  async progress(id, attempt, signal) {
    return unpack(
      await api.GET("/v1/me/challenges/{id}", {
        params: { path: { id }, query: { attemptId: attempt } },
        signal,
      }),
    );
  },
  async replay(id, signal) {
    const value = unpack(
      await api.GET("/v1/runs/{id}/ghost", { params: { path: { id } }, signal }),
    );
    if (!("attemptId" in value)) throw new TransportError(409, "challenge.changed");
    return value;
  },
  async submit(envelope, signal) {
    return unpack(
      await api.POST("/v1/runs", {
        signal,
        params: {
          header: {
            "X-Cogore-CSRF": "1",
            "Idempotency-Key": envelope.id,
            "Challenge-Attempt": envelope.attemptId,
            "Content-Version": envelope.contentVersion,
          },
        },
        body: envelope.body,
      }),
    );
  },
};
