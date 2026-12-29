# Compose services

The default file is for local development. It uses local test secrets, Mailpit, and an optional local S3 service (versitygw). Do not deploy this file.

```sh
docker compose -f infra/compose/docker-compose.dev.yml up --build
```

`/healthz` checks the API process. `/readyz` checks Postgres and Redis. The API has real account, run, board, room, duel, and daily handlers. Unfinished routes return an explicit error. The worker dispatches durable jobs. These files do not mean that all launch gates have passed.

Postgres and Redis have no published ports. The local S3 service and Mailpit publish only local ports. Redis uses AOF, `maxmemory 1gb`, and `noeviction`.

The API, worker, Postgres, and Redis have no default container CPU or memory limits. An operator can add the optional limits file:

```sh
docker compose -f infra/compose/docker-compose.dev.yml -f infra/compose/docker-compose.limits.yml config --quiet
```

## Production on Dokploy

`docker-compose.dokploy.yml` is the production stack (`docs/deploy.md`, "Dokploy"). Dokploy
clones `main` for each deploy and pulls the public images `ghcr.io/loruorg/cogore` and
`ghcr.io/loruorg/cogore-postgres` that `.github/workflows/deploy.yml` made.

- Postgres 18 and Redis 8 are Dokploy database services on `dokploy-network`. The Compose
  file builds the database and Redis URLs from `POSTGRES_HOST`, `REDIS_HOST` and the
  passwords.
- Order: `db-bootstrap` (roles and grants; the only service with the administrator
  password), `predeploy-backup` (a dump), `migrate` (owner role), `adopt-content` (leaderboard version), `api` and `worker`
  (runtime role), then `release-done`. A failure stops the deploy. The workflow then deploys
  the site on Cloudflare Workers.
- `backup` uploads WAL every minute, takes a base backup every 7 days and a nightly dump
  (`BACKUP_WAL=on`). The Dokploy Postgres service writes the WAL into the external volume
  `cogore-wal-spool` with its command arguments (`infra/postgres/dokploy`); `wal-spool-init`
  gives the volume to the postgres user. Failure alerts go through the email Worker.
- Logs: the `local` driver with a size cap for each container (`docs/deploy.md`, "Logs").
- `.env.dokploy.example` lists every setting, one comment line each, with its mark
  (secret, create, fixed, optional).

```sh
docker compose --env-file /private/cogore-dokploy.env -f infra/compose/docker-compose.dokploy.yml config --quiet
```

## Image stack

`docker-compose.prod.yml` runs release images from a registry, pinned by digest
(`release.yml` with `deploy` on). It is not the production stack now. Use it for a stack
that must have the WAL archive and point-in-time restore:

- One release image (`Dockerfile`, target `release`) holds both programs, the built site,
  the content packs, the content source and the glossary. No host folder is mounted. The
  API and worker check at start that the site, packs and program are one release.
- `api` has no host port. It joins the external `dokploy-network`, where Traefik reaches
  port 8080. `/metrics` is on port 9090 inside the Compose network only.
- Order: `postgres` and `redis` healthy, `predeploy-backup` (a dump), `migrate` (owner
  role), then `api` and `worker` (runtime role). A failure stops the deploy.
- `postgres` and `backup` use the Postgres image from `infra/postgres` (WAL archive, dumps,
  base backups, restore drill: `docs/runbooks/backup-restore.md`).
- `APP_ENV=prod`, app email through the Cloudflare email Worker (`EMAIL_PROVIDER=cloudflare`), Redis authentication, digest-pinned images, read-only app
  files, journald logs (14 days on the host), health checks for `api`, `worker` and
  `backup`, and `stop_grace_period` for a clean stop.

`.env.example` lists every setting with placeholders. Set the values in the Dokploy
environment, or in a private file with permissions `0600` outside the repository. Use
`config --quiet` to avoid printing secrets:

```sh
docker compose --env-file /private/cogore.env -f infra/compose/docker-compose.prod.yml config --quiet
```

- Set `PUBLIC_SITE_URL`, `PUBLIC_API_URL`, and `PUBLIC_CDN_URL` to HTTPS URLs. Set `WEBAUTHN_RP_ID` to the site host. Set `TRUSTED_PROXY_CIDRS` to the `dokploy-network` subnet only. Do not trust every address.
- Set `DATABASE_URL` to the runtime role `cogore_app` and `DATABASE_MIGRATE_URL` to the owner role `cogore_owner`, with URL-encoded passwords. Set the four `POSTGRES_*PASSWORD` values; the init script reads them when the volume is new. Use a separate random `REDIS_PASSWORD` with only base64url characters. This permits safe use in the Redis URL.
- Generate each of `SESSION_PEPPER`, `EMAIL_CODE_PEPPER`, `DOC_TOKEN_KEY`, and `TOTP_ENC_KEY` from 32 random bytes and encode it as base64url without padding. Do not reuse a key. Production startup rejects missing keys and development defaults.
- Set `UNSUBSCRIBE_CURRENT_KEY_ID` and secret `UNSUBSCRIBE_KEYRING` to the same ring on API and worker services. Entries have `id`, `key` (32 distinct random bytes in canonical base64url), and `verifyUntil` (RFC3339 UTC). Keep every verifier until the last issued 90-day link expires. IDs cannot be reused with other key bytes. Startup and issuance reject missing required keys or short lifetimes. Install a ring that includes old and new keys on all services before selecting the new current ID. A ring has at most 256 entries and 65,536 JSON bytes. A larger ring is rejected as a whole; no verifier is removed to make room. A missing local ring keeps notices unsent; it does not make unsigned links.
- Set the GitHub client ID and secret, the Turnstile secret, the email sender, the email Worker URL and its secret. Production has no SMTP account. Mailpit is not in the production file.
- Set the R2 endpoint (HTTPS), access key, secret key, and two different bucket names. Outside development the API and worker refuse to start without them.
- Set the backup bucket, its keys, the public age keys and the alert address.

Provider calls are off by default: the budget is zero and no chat key or model is set. To enable them, an operator must set the provider keys, task models, budget, and slices. `JEV_API_KEY` is separate from the chat key. A foreign Jev host never receives the OpenRouter key. This configuration does not authorize calls or uploads.

There is no fixed production host size. If a data service moves to another host, use a private network.

Validate the file rules without starting a service:

```sh
node --test infra/compose/config.test.mjs
```

For both production files, this checks each missing required value, no host ports, the Dokploy network, the migration and backup order, the database roles, the backup settings, the environment template, and the resource limits. For the Dokploy file it also checks the build targets and limits, that only `db-bootstrap` gets the administrator password, and that only `site-deploy` gets the Cloudflare token. The Postgres 18 and Redis 8 digests were read from the local official image cache. This is configuration evidence only. Production startup, origin protection, and capacity proof remain required.

The backup chain has its own Docker test (about 2 minutes): roles, dump, base backup, WAL upload, restore drill, point-in-time restore, and the backup service loop:

```sh
COGORE_BACKUP_E2E=1 node --test infra/postgres/test/backup.test.mjs
```

The optional local runtime check starts only an isolated Redis service from the cached pinned image. It removes its own volume afterward and does not publish a port:

```sh
COMPOSE_SERVICE_TESTS=1 node --test infra/compose/config.test.mjs
```

The local check passed with unauthenticated requests rejected, `maxmemory=1073741824`, and `noeviction`. No application or shared service was started or changed by this check.
