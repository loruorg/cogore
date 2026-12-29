import { type components, createApiClient } from "@cogore/api-client";
import type { MessageKey } from "@cogore/i18n";
import { nowTranslator } from "./i18n-core";

export type ApiTypes = components["schemas"];
export const apiOrigin = import.meta.env.PUBLIC_API_URL || "https://api.cogore.com";
export const api = createApiClient(apiOrigin);
export const mutation = { params: { header: { "X-Cogore-CSRF": "1" } } } as const;
export class ApiError extends Error {
  constructor(
    public readonly status: number,
    message: string,
    /** The catalog key of `message`, when the client wrote it. A server detail has none. */
    public readonly key?: MessageKey,
  ) {
    super(message);
  }
}
export function result<T>(value: { data?: T; error?: ApiTypes["Problem"]; response: Response }): T {
  if (!value.response.ok)
    throw new ApiError(
      value.response.status,
      value.error?.detail || "The request failed. Try again.",
      value.error?.detail ? undefined : "error.request",
    );
  return value.data as T;
}
/** The text of an error in the page language. A server detail is shown as the server wrote it. */
export function errorText(error: unknown): string {
  const t = nowTranslator();
  if (!navigator.onLine) return t("error.offline");
  if (error instanceof DOMException && ["NotAllowedError", "AbortError"].includes(error.name))
    return t("error.passkeyUnused");
  if (error instanceof ApiError) return error.key ? t(error.key) : error.message;
  return t("error.connect");
}
