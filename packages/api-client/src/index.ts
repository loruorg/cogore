import createClient from "openapi-fetch";
import type { components, paths } from "./generated";

export type ApiProblem = components["schemas"]["Problem"];
export type { components, operations, paths } from "./generated";
export { isNoticeGeneration } from "./notices";

/** The base URL is the API origin without /v1. Paths include the API version. */
export function createApiClient(baseUrl: string, fetcher: typeof fetch = fetch) {
  const client = createClient<paths>({
    baseUrl,
    credentials: "include",
    fetch: fetcher,
  });
  client.use({
    onRequest({ request }) {
      if (!["GET", "HEAD", "OPTIONS"].includes(request.method)) {
        request.headers.set("X-Cogore-CSRF", "1");
      }
      return request;
    },
  });
  return client;
}
