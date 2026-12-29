// Local provider fixture. Bind only to the loopback interface.

import { createHash, randomUUID } from "node:crypto";
import http from "node:http";
export const turnstileProof = "local-browser-test-proof";
export async function startAuthProvider({
  port,
  apiOrigin,
  turnstileSecret,
  clientId,
  clientSecret,
}) {
  const grants = new Map();
  const tokens = new Map();
  const profiles = new Map();
  const profile = {
    id: 42,
    login: "local-github-player",
    email: "github-player@example.test",
    verified: true,
  };
  const json = (response, status, value) => {
    response.writeHead(status, { "Content-Type": "application/json", "Cache-Control": "no-store" });
    response.end(JSON.stringify(value));
  };
  const server = http.createServer(async (request, response) => {
    try {
      const url = new URL(request.url, "http://localhost");
      let body = "";
      for await (const chunk of request) {
        body += chunk;
        if (body.length > 8192) return json(response, 413, { error: "payload_too_large" });
      }
      const form = new URLSearchParams(body);
      if (url.pathname === "/healthz") return json(response, 200, { status: "ready" });
      if (url.pathname === "/turnstile" && request.method === "POST")
        return json(response, 200, {
          success:
            form.get("secret") === turnstileSecret && form.get("response") === turnstileProof,
        });
      if (url.pathname === "/authorize" && request.method === "GET") {
        if (
          url.searchParams.get("client_id") !== clientId ||
          url.searchParams.get("code_challenge_method") !== "S256" ||
          !url.searchParams.get("state")
        )
          return json(response, 400, { error: "invalid_request" });
        const target = new URL(url.searchParams.get("redirect_uri"));
        if (target.origin !== apiOrigin || target.pathname !== "/v1/auth/github/callback")
          return json(response, 400, { error: "invalid_redirect" });
        const code = randomUUID();
        grants.set(code, {
          challenge: url.searchParams.get("code_challenge"),
          profile: {
            ...(profiles.get(
              request.headers.cookie
                ?.split(";")
                .map((part) => part.trim())
                .find((part) => part.startsWith("cg_fixture_profile="))
                ?.slice("cg_fixture_profile=".length),
            ) ?? profile),
          },
          expires: Date.now() + 60_000,
        });
        target.searchParams.set("code", code);
        target.searchParams.set("state", url.searchParams.get("state"));
        response.writeHead(303, { Location: target.href });
        return response.end();
      }
      if (url.pathname === "/token" && request.method === "POST") {
        const grant = grants.get(form.get("code"));
        grants.delete(form.get("code"));
        const challenge = createHash("sha256")
          .update(form.get("code_verifier") ?? "")
          .digest("base64url");
        if (
          !grant ||
          grant.expires <= Date.now() ||
          grant.challenge !== challenge ||
          form.get("client_secret") !== clientSecret
        )
          return json(response, 400, { error: "invalid_grant" });
        const token = randomUUID();
        tokens.set(token, { profile: grant.profile, expires: Date.now() + 60_000 });
        return json(response, 200, { access_token: token, token_type: "bearer" });
      }
      if (url.pathname === "/fixture/profile" && request.method === "PUT") {
        const next = JSON.parse(body);
        if (
          !Number.isSafeInteger(next.id) ||
          typeof next.login !== "string" ||
          typeof next.email !== "string" ||
          typeof next.verified !== "boolean"
        )
          return json(response, 400, { error: "invalid_profile" });
        const profileId = randomUUID();
        profiles.set(profileId, next);
        response.setHeader(
          "Set-Cookie",
          `cg_fixture_profile=${profileId}; HttpOnly; SameSite=Lax; Path=/; Max-Age=3600`,
        );
        return json(response, 200, { accepted: true });
      }
      const token = tokens.get(request.headers.authorization?.replace(/^Bearer /, ""));
      if (!token || token.expires <= Date.now())
        return json(response, 401, { error: "unauthorized" });
      if (url.pathname === "/user")
        return json(response, 200, { id: token.profile.id, login: token.profile.login });
      if (url.pathname === "/user/emails")
        return json(response, 200, [
          { email: token.profile.email, verified: token.profile.verified, primary: true },
        ]);
      return json(response, 404, { error: "not_found" });
    } catch {
      return json(response, 400, { error: "invalid_request" });
    }
  });
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, "127.0.0.1", resolve);
  });
  return server;
}
