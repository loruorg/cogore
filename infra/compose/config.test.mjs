import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import test from "node:test";

const root = fileURLToPath(new URL("../../", import.meta.url));
const prod = "infra/compose/docker-compose.prod.yml";
const dokploy = "infra/compose/docker-compose.dokploy.yml";
const dev = "infra/compose/docker-compose.dev.yml";
const limits = "infra/compose/docker-compose.limits.yml";
const required = [...new Set(
  [...readFileSync(new URL("docker-compose.prod.yml", import.meta.url), "utf8")
    .matchAll(/\$\{([A-Z0-9_]+):\?required\}/g)].map((match) => match[1]),
)];
const fixture = Object.fromEntries(required.map((key) => [key, "compose-test-only"]));
Object.assign(fixture, {
  COGORE_IMAGE_REPOSITORY: "example.invalid/cogore",
  COGORE_IMAGE_SHA256: "a".repeat(64),
  COGORE_POSTGRES_IMAGE_SHA256: "b".repeat(64),
});

function compose(files, values = {}) {
  return spawnSync("docker", [
    "compose", "--env-file", "/dev/null",
    ...files.flatMap((file) => ["-f", file]), "config", "--format", "json",
  ], {
    cwd: root, encoding: "utf8",
    env: { PATH: process.env.PATH, HOME: process.env.HOME, ...values },
  });
}
function config(files, values) {
  const result = compose(files, values);
  assert.equal(result.status, 0, result.stderr);
  return JSON.parse(result.stdout);
}
function noLimits(services) {
  for (const name of ["api", "worker", "postgres", "redis"]) {
    for (const key of ["cpus", "mem_limit", "memswap_limit"]) {
      assert.equal(services[name][key], undefined, `${name}.${key}`);
    }
    assert.equal(services[name].deploy?.resources?.limits, undefined);
  }
}

test("production fails when any required setting is absent", () => {
  assert.notEqual(compose([prod]).status, 0);
  for (const key of required) {
    const values = { ...fixture };
    delete values[key];
    const result = compose([prod], values);
    assert.notEqual(result.status, 0, key);
    assert.ok(result.stderr.includes(key), `Missing setting: ${key}`);
  }
});

test("production uses pinned images, private stores and a migration barrier", () => {
  const { services, networks, volumes } = config([prod], fixture);
  noLimits(services);
  for (const service of Object.values(services)) {
    assert.match(service.image, /@sha256:[a-f0-9]{64}$/);
    assert.equal(service.ports, undefined, "no host port: Dokploy's Traefik routes the API");
    assert.equal(service.logging.driver, "journald");
  }
  for (const name of ["api", "worker", "migrate"]) {
    const environment = services[name].environment;
    assert.equal(environment.APP_ENV, "prod");
    // App email goes to the Cloudflare email Worker, never to an SMTP account.
    assert.equal(environment.EMAIL_PROVIDER, "cloudflare");
    assert.equal(environment.EMAIL_WORKER_URL, fixture.EMAIL_WORKER_URL);
    assert.equal(environment.EMAIL_WORKER_SECRET, fixture.EMAIL_WORKER_SECRET);
    for (const key of ["SMTP_HOST", "SMTP_USERNAME", "SMTP_PASSWORD"])
      assert.equal(environment[key], undefined, `${name} must not get ${key}`);
    assert.equal(environment.LLM_DAILY_BUDGET_USD, "0");
    assert.equal(environment.WEB_DIST_PATH, "/app/web");
    assert.equal(environment.CONTENT_PACK_PATH, "/app/web/packs/manifest.json");
    assert.equal(environment.REDIS_NAMESPACE, "cogore-prod");
    assert.equal(services[name].read_only, true);
    assert.equal(services[name].volumes, undefined, "site and content are in the image");
    assert.equal(services[name].stop_grace_period, "30s");
  }
  for (const name of ["api", "worker"]) {
    assert.equal(services[name].depends_on.migrate.condition, "service_completed_successfully");
    assert.equal(services[name].environment.DATABASE_URL, fixture.DATABASE_URL);
  }
  // The migration owner and the runtime role are different connections.
  assert.equal(services.migrate.environment.DATABASE_URL, fixture.DATABASE_MIGRATE_URL);
  assert.deepEqual(services.migrate.command, ["cogore-api", "migrate"]);
  assert.equal(services.migrate.restart, "no");
  assert.equal(
    services.migrate.depends_on["predeploy-backup"].condition,
    "service_completed_successfully",
  );
  assert.deepEqual(services["predeploy-backup"].command, ["cogore-dump", "predeploy"]);
  assert.equal(
    services["predeploy-backup"].environment.COGORE_RELEASE_IMAGE,
    fixture.COGORE_IMAGE_SHA256,
  );
  assert.deepEqual(services.api.networks, { default: null, "dokploy-network": null });
  assert.equal(networks["dokploy-network"].external, true);
  assert.ok(services.api.healthcheck.test.includes("http://localhost:8080/readyz"));
  assert.deepEqual(services.worker.healthcheck.test, ["CMD", "cogore-worker", "health"]);
  assert.match(services.redis.command[2], /--requirepass "\${1,2}REDIS_PASSWORD"/);
  assert.match(services.redis.command[2], /--maxmemory 1gb --maxmemory-policy noeviction/);
  assert.equal(services.postgres.environment.POSTGRES_USER, "postgres");
  assert.ok(services.postgres.command.includes("archive_mode=on"));
  assert.ok(services.postgres.command.includes("archive_timeout=240"));
  assert.equal(services.backup.image, services.postgres.image);
  assert.equal(services.backup.user, "postgres");
  assert.equal(services.backup.environment.BACKUP_RETENTION_DAYS, "30");
  assert.equal(services.backup.environment.BACKUP_PREFIX, "prod");
  assert.equal(services.backup.environment.PGUSER, "cogore_backup");
  assert.deepEqual(services.backup.healthcheck.test, ["CMD", "cogore-backup-check"]);
  // Production has no SMTP account: all mail goes through the Cloudflare email Worker.
  for (const key of ["SMTP_HOST", "SMTP_USERNAME", "SMTP_PASSWORD"])
    assert.equal(services.backup.environment[key], undefined, `backup must not get ${key}`);
  assert.ok(volumes["wal-spool"] && volumes["backup-state"]);
});

test("staging changes only the stage names", () => {
  const { services } = config([prod], { ...fixture, COGORE_STAGE: "staging" });
  assert.equal(services.api.environment.APP_ENV, "prod");
  assert.equal(services.api.environment.REDIS_NAMESPACE, "cogore-staging");
  assert.equal(services.backup.environment.BACKUP_PREFIX, "staging");
});

test("resource limits apply only when the operator adds the override", () => {
  noLimits(config([dev]).services);
  for (const base of [dev, prod]) {
    const { services } = config([base, limits], fixture);
    for (const name of ["api", "worker", "postgres", "redis"]) {
      assert.ok(Number(services[name].cpus) > 0);
      assert.ok(Number(services[name].mem_limit) > 0);
    }
  }
});

test("the production Redis command enforces auth and its memory policy", {
  skip: process.env.COMPOSE_SERVICE_TESTS !== "1",
}, () => {
  const project = `cogore-compose-proof-${process.pid}`;
  const run = (args) => spawnSync("docker", [
    "compose", "--project-name", project, "--env-file", "/dev/null", "-f", prod, ...args,
  ], {
    cwd: root, encoding: "utf8", timeout: 30_000,
    env: { PATH: process.env.PATH, HOME: process.env.HOME, ...fixture },
  });
  try {
    const start = run(["up", "--no-deps", "--pull", "never", "--wait", "--wait-timeout", "20", "redis"]);
    assert.equal(start.status, 0, start.stderr);
    const unauthenticated = run(["exec", "-T", "redis", "redis-cli", "ping"]);
    assert.match(unauthenticated.stdout, /NOAUTH/);
    const authenticated = run(["exec", "-T", "redis", "/bin/sh", "-ec", 'REDISCLI_AUTH="$REDIS_PASSWORD" redis-cli --raw CONFIG GET maxmemory maxmemory-policy']);
    assert.equal(authenticated.status, 0, authenticated.stderr);
    assert.match(authenticated.stdout, /1073741824/);
    assert.match(authenticated.stdout, /noeviction/);
  } finally {
    const stop = run(["down", "--volumes", "--remove-orphans"]);
    assert.equal(stop.status, 0, stop.stderr);
  }
});

test("the environment template lists every production setting and holds no secret", () => {
  const template = readFileSync(new URL(".env.example", import.meta.url), "utf8");
  const keys = new Map(
    [...template.matchAll(/^([A-Z][A-Z0-9_]*)=(.*)$/gm)].map((match) => [match[1], match[2]]),
  );
  const used = [
    ...readFileSync(new URL("docker-compose.prod.yml", import.meta.url), "utf8").matchAll(
      /\$\{([A-Z][A-Z0-9_]*)(?::[?-][^}]*)?\}/g,
    ),
  ].map((match) => match[1]);
  for (const key of new Set(used)) assert.ok(keys.has(key), `.env.example misses ${key}`);
  for (const [key, value] of keys) {
    if (/PASSWORD|SECRET|PEPPER|_KEY$|KEYRING|TOKEN/.test(key) && !/_KEY_ID$/.test(key))
      assert.ok(value === "" || /^<[^>]+>$/.test(value), `${key} must be empty in the template`);
  }
});

const dokployText = readFileSync(new URL("docker-compose.dokploy.yml", import.meta.url), "utf8");
const dokployRequired = [...new Set(
  [...dokployText.matchAll(/\$\{([A-Z0-9_]+):\?required\}/g)].map((match) => match[1]),
)];
const dokployFixture = Object.fromEntries(dokployRequired.map((key) => [key, `${key.toLowerCase()}-test`]));
Object.assign(dokployFixture, {
  POSTGRES_HOST: "cogore-postgres-test",
  REDIS_HOST: "cogore-redis-test",
  TRUSTED_PROXY_CIDRS: "10.0.1.0/24",
});
const appServices = ["migrate", "api", "worker"];

test("Dokploy fails when any required setting is absent", () => {
  assert.notEqual(compose([dokploy]).status, 0);
  for (const key of dokployRequired) {
    const values = { ...dokployFixture };
    delete values[key];
    const result = compose([dokploy], values);
    assert.notEqual(result.status, 0, key);
    assert.ok(result.stderr.includes(key), `Missing setting: ${key}`);
  }
});

test("Dokploy pulls the images from the registry and uses the Dokploy databases", () => {
  const { services, networks, volumes } = config([dokploy], dokployFixture);
  assert.deepEqual(Object.keys(services).sort(), [
    "adopt-content", "api", "backup", "db-bootstrap", "migrate", "predeploy-backup", "release-done",
    "wal-spool-init", "worker",
  ]);
  // The server builds nothing: each deploy pulls the public images that deploy.yml pushed.
  const release = "ghcr.io/loruorg/cogore:latest";
  const tools = "ghcr.io/loruorg/cogore-postgres:latest";
  for (const [name, service] of Object.entries(services)) {
    assert.equal(service.build, undefined, `${name} does not build on the server`);
    assert.equal(service.pull_policy, "always", `${name} pulls on each deploy`);
    assert.equal(service.ports, undefined, `${name} has no host port`);
    assert.equal(service.logging.driver, "local", `${name} rotates its log`);
    assert.ok(service.logging.options["max-size"] && service.logging.options["max-file"], name);
    for (const key of ["cpus", "mem_limit", "memswap_limit"]) assert.equal(service[key], undefined);
    assert.equal(service.deploy?.resources?.limits, undefined);
  }
  for (const name of [...appServices, "adopt-content", "release-done"])
    assert.equal(services[name].image, release);
  for (const name of ["db-bootstrap", "predeploy-backup", "backup", "wal-spool-init"])
    assert.equal(services[name].image, tools);
  // This repository is public: no workflow may use a self-hosted runner, and only main may
  // deploy. The secrets are in the environment `deploy`, which only main can use.
  const workflows = new URL("../../.github/workflows/", import.meta.url);
  for (const file of readdirSync(workflows))
    assert.doesNotMatch(readFileSync(new URL(file, workflows), "utf8"), /self-hosted/, file);
  const trigger = readFileSync(new URL("deploy.yml", workflows), "utf8");
  assert.match(trigger, /\non:\n {2}push:\n {4}branches: \[main\]\n {2}workflow_dispatch:\n\n/);
  assert.match(trigger, /environment:\n {6}name: deploy\n/);
  assert.equal(trigger.match(/github\.ref == 'refs\/heads\/main'/g).length, 2);

  // Only db-bootstrap gets the administrator of the Dokploy Postgres.
  for (const [name, service] of Object.entries(services)) {
    const text = JSON.stringify(service.environment ?? {});
    if (name === "db-bootstrap") continue;
    assert.ok(!text.includes(dokployFixture.POSTGRES_ADMIN_PASSWORD), `${name} has the admin password`);
    assert.ok(!text.includes(dokployFixture.POSTGRES_ADMIN_USER), `${name} has the admin user`);
  }
  const bootstrap = services["db-bootstrap"].environment;
  assert.equal(bootstrap.PGUSER, dokployFixture.POSTGRES_ADMIN_USER);
  assert.equal(bootstrap.PGPASSWORD, dokployFixture.POSTGRES_ADMIN_PASSWORD);
  assert.equal(bootstrap.PGHOST, "cogore-postgres-test");
  assert.deepEqual(services["db-bootstrap"].command, ["cogore-db-bootstrap"]);
  assert.equal(bootstrap.COGORE_BACKUP_REPLICATION, "on");

  // Roles: the runtime role for api and worker, the owner only for migrate.
  const url = (role, password) =>
    `postgres://${role}:${password}@cogore-postgres-test:5432/cogore`;
  for (const name of ["api", "worker"]) {
    const environment = services[name].environment;
    assert.equal(environment.DATABASE_URL, url("cogore_app", dokployFixture.POSTGRES_APP_PASSWORD));
    assert.equal(environment.REDIS_URL, `redis://:${dokployFixture.REDIS_PASSWORD}@cogore-redis-test:6379`);
    assert.deepEqual(Object.keys(services[name].networks).sort(), ["default", "dokploy-network"]);
  }
  assert.equal(
    services.migrate.environment.DATABASE_URL,
    url("cogore_owner", dokployFixture.POSTGRES_OWNER_PASSWORD),
  );
  assert.deepEqual(services.migrate.command, ["cogore-api", "migrate"]);
  for (const name of appServices) {
    const environment = services[name].environment;
    assert.equal(environment.APP_ENV, "prod");
    assert.equal(environment.EMAIL_PROVIDER, "cloudflare");
    assert.equal(environment.TRUSTED_PROXY_CIDRS, "10.0.1.0/24");
    assert.equal(environment.LLM_DAILY_BUDGET_USD, "0");
    assert.equal(environment.REDIS_NAMESPACE, "cogore-prod");
    assert.equal(environment.CLOUDFLARE_API_TOKEN, undefined);
    for (const key of ["SMTP_HOST", "SMTP_USERNAME", "SMTP_PASSWORD"]) assert.equal(environment[key], undefined);
    assert.equal(services[name].read_only, true);
    assert.equal(services[name].volumes, undefined, "site and content are in the image");
  }

  // Order: roles, dump, migration, programs, end of deploy.
  assert.equal(services["predeploy-backup"].depends_on["db-bootstrap"].condition, "service_completed_successfully");
  assert.equal(services.migrate.depends_on["predeploy-backup"].condition, "service_completed_successfully");
  assert.equal(services.backup.depends_on["db-bootstrap"].condition, "service_completed_successfully");
  assert.equal(services.api.depends_on.migrate.condition, "service_completed_successfully");
  // The leaderboards stop when no release tells them its content version.
  assert.deepEqual(services["adopt-content"].command, ["cogore-worker", "--set-leaderboard-source-version"]);
  assert.equal(services["adopt-content"].depends_on.migrate.condition, "service_completed_successfully");
  assert.equal(services.worker.depends_on["adopt-content"].condition, "service_completed_successfully");
  assert.equal(services["release-done"].depends_on.api.condition, "service_healthy");
  assert.equal(services["release-done"].depends_on.worker.condition, "service_healthy");
  for (const name of ["db-bootstrap", "predeploy-backup", "migrate", "adopt-content", "release-done", "wal-spool-init"])
    assert.equal(services[name].restart, "no", name);
  assert.ok(services.api.healthcheck.test.includes("http://localhost:8080/readyz"));
  assert.deepEqual(services.worker.healthcheck.test, ["CMD", "cogore-worker", "health"]);

  // Backups: WAL from the shared spool volume, base backups, dumps; 30 days; backup role.
  const backup = services.backup.environment;
  assert.equal(backup.BACKUP_WAL, "on");
  assert.equal(backup.BACKUP_ALERT_EMAIL, "contact@cogore.com");
  assert.equal(backup.EMAIL_WORKER_URL, dokployFixture.EMAIL_WORKER_URL);
  assert.equal(backup.EMAIL_WORKER_SECRET, dokployFixture.EMAIL_WORKER_SECRET);
  assert.equal(volumes["wal-spool"].external, true);
  assert.equal(volumes["wal-spool"].name, "cogore-wal-spool");
  const spool = (name) =>
    services[name].volumes.find((v) => v.target === "/var/lib/cogore/wal-spool")?.source;
  assert.equal(spool("backup"), "wal-spool");
  assert.equal(spool("wal-spool-init"), "wal-spool");
  assert.equal(services["wal-spool-init"].network_mode, "none");
  assert.equal(services.backup.depends_on["wal-spool-init"].condition, "service_completed_successfully");
  assert.equal(backup.BACKUP_RETENTION_DAYS, "30");
  assert.equal(backup.BACKUP_PREFIX, "prod");
  assert.equal(backup.BACKUP_BUCKET, "cogore-backups");
  assert.equal(backup.PGUSER, "cogore_backup");
  assert.deepEqual(services["predeploy-backup"].environment, backup);
  assert.deepEqual(services["predeploy-backup"].command, ["cogore-dump", "predeploy"]);
  assert.deepEqual(services.backup.healthcheck.test, ["CMD", "cogore-backup-check"]);
  assert.ok(volumes["backup-state"]);

  // The server has no Cloudflare deploy token: the workflow deploys the site.
  assert.doesNotMatch(dokployText, /CLOUDFLARE_API_TOKEN/);
  assert.equal(services["release-done"].network_mode, "none");
  assert.equal(networks["dokploy-network"].external, true);
});

test("the Dokploy environment template lists every setting with a comment and no secret", () => {
  const template = readFileSync(new URL(".env.dokploy.example", import.meta.url), "utf8");
  const lines = template.split("\n");
  const keys = new Map();
  lines.forEach((line, index) => {
    const match = line.match(/^([A-Z][A-Z0-9_]*)=(.*)$/);
    if (!match) return;
    keys.set(match[1], match[2]);
    assert.match(lines[index - 1], /^# \[/, `${match[1]} needs one comment line with its mark`);
  });
  const used = [...dokployText.matchAll(/\$\{([A-Z][A-Z0-9_]*)(?::[?-][^}]*)?\}/g)].map((m) => m[1]);
  for (const key of new Set(used)) assert.ok(keys.has(key), `.env.dokploy.example misses ${key}`);
  for (const key of keys.keys()) assert.ok(used.includes(key), `${key} is not used by the Compose file`);
  for (const [key, value] of keys) {
    if (/PASSWORD|SECRET|PEPPER|_KEY$|KEYRING|TOKEN/.test(key) && !/_KEY_ID$/.test(key))
      assert.equal(value, "", `${key} must be empty in the template`);
  }
});
