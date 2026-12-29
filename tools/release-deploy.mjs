// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: The deploy step reads its CI inputs.
/**
 * Release deploy step for the Dokploy Compose stack (docs/deploy.md). It changes only
 * COGORE_IMAGE_SHA256 (and COGORE_IMAGE_REPOSITORY when it differs) in the Compose
 * environment, then starts a deploy. It never prints the environment: it holds secrets.
 *
 *   DOKPLOY_URL=https://dokploy.example DOKPLOY_COMPOSE_ID=... DOKPLOY_API_KEY=... \
 *   COGORE_IMAGE_REPOSITORY=ghcr.io/owner/cogore COGORE_IMAGE_SHA256=<64 hex> \
 *   node tools/release-deploy.mjs [--dry-run]
 *
 * The API calls follow the Dokploy REST API (compose.one, compose.update, compose.deploy
 * with the x-api-key header). Check them against the Swagger page of your Dokploy version.
 * It is only for an image stack (docker-compose.prod.yml). It refuses the Compose service
 * that builds from Git (docker-compose.dokploy.yml): a push to main deploys that one.
 */
import path from "node:path";
import { pathToFileURL } from "node:url";

/** Sets KEY=value lines in a dotenv text. Other lines stay byte for byte the same. */
export function setEnvironmentLines(text, values) {
  const lines = text.split("\n");
  const changed = [];
  for (const [key, value] of Object.entries(values)) {
    if (!/^[A-Z][A-Z0-9_]*$/.test(key) || /[\r\n]/.test(value))
      throw new Error(`Invalid environment line: ${key}`);
    const index = lines.findIndex((line) => line.startsWith(`${key}=`));
    const line = `${key}=${value}`;
    if (index === -1) {
      if (lines.at(-1) === "") lines.splice(lines.length - 1, 0, line);
      else lines.push(line);
      changed.push(key);
    } else if (lines[index] !== line) {
      lines[index] = line;
      changed.push(key);
    }
  }
  return { text: lines.join("\n"), changed };
}

export function deployInputs(env) {
  const base = new URL(env.DOKPLOY_URL ?? "");
  if (base.protocol !== "https:") throw new Error("DOKPLOY_URL must be an HTTPS URL.");
  for (const name of ["DOKPLOY_COMPOSE_ID", "DOKPLOY_API_KEY"])
    if (!env[name]) throw new Error(`${name} is required.`);
  if (!/^[a-f0-9]{64}$/.test(env.COGORE_IMAGE_SHA256 ?? ""))
    throw new Error("COGORE_IMAGE_SHA256 must be 64 hex characters, without sha256:.");
  if (!/^[a-z0-9.-]+(?::\d+)?\/[a-z0-9._/-]+$/.test(env.COGORE_IMAGE_REPOSITORY ?? ""))
    throw new Error("COGORE_IMAGE_REPOSITORY must be a lowercase image name.");
  return {
    base: base.origin,
    composeId: env.DOKPLOY_COMPOSE_ID,
    key: env.DOKPLOY_API_KEY,
    values: {
      COGORE_IMAGE_REPOSITORY: env.COGORE_IMAGE_REPOSITORY,
      COGORE_IMAGE_SHA256: env.COGORE_IMAGE_SHA256,
    },
  };
}

export async function deploy({
  env = process.env,
  fetcher = fetch,
  dryRun = false,
  log = console.log,
}) {
  const inputs = deployInputs(env);
  const call = async (method, name, body) => {
    const url = new URL(`/api/${name}`, inputs.base);
    if (method === "GET") url.searchParams.set("composeId", inputs.composeId);
    const response = await fetcher(url, {
      method,
      headers: {
        "x-api-key": inputs.key,
        "content-type": "application/json",
        accept: "application/json",
      },
      body: body ? JSON.stringify(body) : undefined,
    });
    // The body can contain secrets. Report the status only.
    if (!response.ok) throw new Error(`Dokploy ${name} answered ${response.status}.`);
    return response.headers.get("content-type")?.includes("json") ? response.json() : null;
  };
  const compose = await call("GET", "compose.one");
  if (typeof compose?.env !== "string")
    throw new Error("Dokploy compose.one returned no environment.");
  if (
    !/\bCOGORE_IMAGE_SHA256=/.test(compose.env) ||
    /dokploy\.ya?ml$/.test(compose.composePath ?? "")
  )
    throw new Error(
      "This Compose service does not run release images. The Git-built service deploys on a push to main.",
    );
  const { text, changed } = setEnvironmentLines(compose.env, inputs.values);
  log(`Changed environment keys: ${changed.join(", ") || "none"}`);
  if (dryRun) return { changed, deployed: false };
  if (changed.length)
    await call("POST", "compose.update", { composeId: inputs.composeId, env: text });
  await call("POST", "compose.deploy", { composeId: inputs.composeId });
  log(`Deploy started for image digest ${inputs.values.COGORE_IMAGE_SHA256.slice(0, 12)}.`);
  return { changed, deployed: true };
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  try {
    await deploy({ dryRun: process.argv.includes("--dry-run") });
  } catch (error) {
    console.error(`[release-deploy] ${error.message}`);
    process.exitCode = 1;
  }
}
