import type { SignInMethods } from "../auth/methods";

/**
 * What the GitHub row of the sign-in methods shows. A connected account can always be
 * disconnected. "Connect" shows only when the API has GitHub sign-in on; while the
 * answer is not known, or when GitHub is off, the row is hidden.
 */
export function githubRow(
  connected: boolean,
  methods: SignInMethods | undefined,
): "disconnect" | "connect" | null {
  if (connected) return "disconnect";
  return methods?.github ? "connect" : null;
}
