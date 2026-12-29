// Local test administration. Credentials stay in child environment fields.
import { execFile } from "node:child_process";
import { promisify } from "node:util";

const execute = promisify(execFile);
const databasePattern = /^cogore_wq_[a-f0-9]{24}$/;
const namespacePattern = /^cogore-wq-[a-f0-9]{24}$/;
function localUrl(raw, protocols) {
  const value = new URL(raw);
  if (
    !protocols.includes(value.protocol) ||
    !["localhost", "127.0.0.1", "[::1]"].includes(value.hostname)
  )
    throw Error("Work queue test services must use loopback hosts.");
  return value;
}
function container(value) {
  if (value !== undefined && !/^[a-zA-Z0-9][a-zA-Z0-9_.-]{0,127}$/.test(value))
    throw Error("The explicit local container identifier is invalid.");
  return value;
}
export function createWorkQueueAdmin(options, run = execute) {
  const pg = localUrl(options.databaseUrl, ["postgres:", "postgresql:"]);
  const redis = localUrl(options.redisUrl, ["redis:"]);
  const pgContainer = container(options.postgresContainer),
    redisContainer = container(options.redisContainer);
  const databases = new Set(),
    namespaces = new Set();
  const safeEnv = { PATH: process.env.PATH };
  async function command(binary, args, env, dockerId, dockerEnv) {
    try {
      return await run(binary, args, {
        env: { ...safeEnv, ...env },
        timeout: 15000,
        maxBuffer: 1024 * 1024,
      });
    } catch (error) {
      if (error.code !== "ENOENT" || !dockerId) throw error;
      const fields = Object.keys(dockerEnv).flatMap((key) => ["-e", key]);
      return run("docker", ["exec", ...fields, dockerId, binary, ...args], {
        env: { ...safeEnv, ...dockerEnv },
        timeout: 15000,
        maxBuffer: 1024 * 1024,
      });
    }
  }
  async function sql(query, database = decodeURIComponent(pg.pathname.slice(1)) || "postgres") {
    const common = {
      PGUSER: decodeURIComponent(pg.username),
      PGPASSWORD: decodeURIComponent(pg.password),
      PGDATABASE: database,
      PGCONNECT_TIMEOUT: "5",
    };
    const response = await command(
      "psql",
      ["-At", "-v", "ON_ERROR_STOP=1", "-c", query],
      { ...common, PGHOST: pg.hostname.replace(/^\[|\]$/g, ""), PGPORT: pg.port || "5432" },
      pgContainer,
      { ...common, PGHOST: "127.0.0.1", PGPORT: String(options.postgresContainerPort ?? 5432) },
    );
    return response.stdout.trim();
  }
  async function redisCommand(args) {
    const auth = redis.password ? { REDISCLI_AUTH: decodeURIComponent(redis.password) } : {};
    const common = [
      ...(redis.username ? ["--user", decodeURIComponent(redis.username)] : []),
      "-n",
      redis.pathname.slice(1) || "0",
    ];
    try {
      return await run(
        "redis-cli",
        [
          "-h",
          redis.hostname.replace(/^\[|\]$/g, ""),
          "-p",
          redis.port || "6379",
          ...common,
          ...args,
        ],
        { env: { ...safeEnv, ...auth }, timeout: 15000, maxBuffer: 1024 * 1024 },
      );
    } catch (error) {
      if (error.code !== "ENOENT" || !redisContainer) throw error;
      return run(
        "docker",
        [
          "exec",
          ...Object.keys(auth).flatMap((key) => ["-e", key]),
          redisContainer,
          "redis-cli",
          "-h",
          "127.0.0.1",
          "-p",
          String(options.redisContainerPort ?? 6379),
          ...common,
          ...args,
        ],
        { env: { ...safeEnv, ...auth }, timeout: 15000, maxBuffer: 1024 * 1024 },
      );
    }
  }
  function ownedDatabase(name) {
    if (!databasePattern.test(name) || !databases.has(name))
      throw Error("Database is outside the owned test scope.");
  }
  return {
    async createDatabase(name) {
      if (!databasePattern.test(name) || databases.has(name))
        throw Error("The private database name is invalid or already owned.");
      if ((await sql(`SELECT count(*) FROM pg_database WHERE datname='${name}'`)) !== "0")
        throw Error("The private database already exists.");
      await sql(`CREATE DATABASE "${name}"`);
      databases.add(name);
    },
    async reserveNamespace(name) {
      if (!namespacePattern.test(name) || namespaces.has(name))
        throw Error("The private Redis namespace is invalid or already owned.");
      if ((await redisCommand(["--scan", "--pattern", `${name}:*`])).stdout.trim())
        throw Error("The private Redis namespace already exists.");
      namespaces.add(name);
    },
    async setCurrentVersions(name, versions) {
      ownedDatabase(name);
      for (const value of [versions.contentVersion, versions.simVersion])
        if (typeof value !== "string" || !/^[a-zA-Z0-9._-]{1,128}$/.test(value))
          throw Error("The test pack version is invalid.");
      await sql(
        `BEGIN; SELECT pg_advisory_xact_lock(72042); INSERT INTO feature_flags(key,value) VALUES ('leaderboard.source_version',to_jsonb('${versions.contentVersion}'::text)),('leaderboard.sim_version',to_jsonb('${versions.simVersion}'::text)) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value; COMMIT;`,
        name,
      );
    },
    async dropDatabase(name) {
      ownedDatabase(name);
      await sql(`DROP DATABASE "${name}" WITH (FORCE)`);
      const absent =
        (await sql(`SELECT count(*) FROM pg_database WHERE datname='${name}'`)) === "0";
      if (!absent) throw Error("The private database is still present after cleanup.");
      databases.delete(name);
      return { database: name, databaseAbsent: true };
    },
    async clearNamespace(name) {
      if (!namespacePattern.test(name) || !namespaces.has(name))
        throw Error("Redis namespace is outside the owned test scope.");
      const rows = (await redisCommand(["--scan", "--pattern", `${name}:*`])).stdout
        .split(/\r?\n/u)
        .filter(Boolean);
      if (rows.some((key) => !key.startsWith(`${name}:`)))
        throw Error("Redis returned a key outside the owned namespace.");
      for (let index = 0; index < rows.length; index += 64)
        await redisCommand(["UNLINK", ...rows.slice(index, index + 64)]);
      const remaining = (await redisCommand(["--scan", "--pattern", `${name}:*`])).stdout.trim();
      if (remaining) throw Error("The private Redis namespace is not empty after cleanup.");
      namespaces.delete(name);
      return { redisNamespace: name, redisKeysRemoved: rows.length, redisEmpty: true };
    },
  };
}
