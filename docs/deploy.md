# Deploy

This page tells how a commit gets to production. The version rules are in
`docs/release.md`. The runbooks are in `docs/runbooks/`.

## First operator steps

Do these steps once.

1. Add the zone `cogore.com` to Cloudflare.
2. At Spaceship, set the nameservers of `cogore.com` to the two Cloudflare nameservers.
   Wait until Cloudflare shows the zone as active.
3. Connect mail for `cogore.com`: MX, SPF and DKIM records in Cloudflare for Zoho. Then
   add the alias `contact@cogore.com`. Until this step is done, `contact@cogore.com` gets
   no mail, and `SECURITY.md` has no working address. App email goes out through
   Cloudflare (see "Email").

The operator is Internet Technology Services LLC (United States). The only public contact
address is `contact@cogore.com`.

## Layout

| Part | Host | Source |
|---|---|---|
| Site `cogore.com` | Cloudflare Workers static assets | `infra/cloudflare/wrangler.jsonc`, `infra/cloudflare/worker.mjs` |
| `www.cogore.com` | a proxied DNS record and a Cloudflare redirect rule ("www to root", 301) | the zone, not in this repository |
| API `api.cogore.com`, worker, backup | Dokploy Compose service `cogore` | `infra/compose/docker-compose.dokploy.yml` |
| Postgres 18, Redis 8 | Dokploy database services in the Dokploy project `Cogore` | official images |
| Objects `cdn.cogore.com` | Cloudflare R2 (`cogore-public`, `cogore-private`) | API settings `R2_*` |
| App email `mailer.cogore.com` | Cloudflare Worker `cogore-email` and Cloudflare Email Service | `infra/cloudflare/email` |
| Mail to `cogore.com` | Zoho (root MX) | DNS only |
| Backups | Backblaze B2 bucket `cogore-backups` (S3-compatible API) | `infra/postgres` |

One build makes the release image: the API and worker programs, the built site, the
content packs, the content source and the glossary (`infra/compose/Dockerfile`, target
`release`). The API and worker refuse to start when the site files, the packs and the
program are not from one release (`crates/common/src/config/release.rs`). The deploy uploads
the same site files to Cloudflare Workers.

## One push, one deploy

A push to `main` starts `.github/workflows/deploy.yml`. Everything runs in this repository on
GitHub-hosted runners, and the images are public. The server does not build.

1. `images` calls `release-image.yml`. Two jobs run in parallel: `site` makes the release build
   of the site and runs the release check; `programs` builds the API and the worker and runs
   the share card font proof. The job `image` puts both into `ghcr.io/loruorg/cogore`, with
   SBOM and provenance. A running build always finishes. Each push that waits
   gets its turn, in push order.
2. `postgres` calls `postgres-image.yml`. It builds and tests
   `ghcr.io/loruorg/cogore-postgres` only when `infra/postgres` changed. The tag names the
   content of the folder.
3. `live` starts when both images exist, one deploy at a time. It points the tag `latest` of
   both images at the new digests, then calls the deploy webhook of the Dokploy Compose service
   `cogore`. The watch path of the service is `.dokploy-deploy`, a file that no commit changes,
   so the push itself does not start a deploy before the images exist.
4. Dokploy clones `main`, writes the Environment tab into `infra/compose/.env`, and runs
   `docker compose -p <app name> -f infra/compose/docker-compose.dokploy.yml up -d --build --remove-orphans`.
   Each service has `pull_policy: always`, so the server pulls the `latest` images. The services
   start in this order:

   | Service | Kind | Does |
   |---|---|---|
   | `db-bootstrap` | one-shot | Makes the roles `cogore_owner`, `cogore_app`, `cogore_backup`, the database owner and the grants on the Dokploy Postgres (`infra/postgres/bin/cogore-db-bootstrap`). Only this service gets the administrator password. It changes nothing when all is current. |
   | `predeploy-backup` | one-shot | A dump to the backup bucket before the migration. |
   | `migrate` | one-shot | `cogore-api migrate` with the owner role. |
   | `adopt-content` | one-shot | Tells the database the content version of this release, so that the worker refreshes the leaderboards. It deletes the cached leaderboards of another version, never a run. |
   | `api` | service | Port 8080, route `api.cogore.com` (Compose labels, Cloudflare addresses only), runtime role. |
   | `worker` | service | Jobs and cron, runtime role. |
   | `wal-spool-init` | one-shot | Gives the WAL spool volume `cogore-wal-spool` to the postgres user. |
   | `backup` | service | WAL upload every minute, base backup every 7 days, nightly dump, expiry after 30 days, alert emails. |
   | `release-done` | one-shot | Waits for a healthy `api` and a healthy `worker`. |

5. `live` waits until `https://api.cogore.com/healthz` reports the new revision. Dokploy starts one deploy
   at a time for all projects, so the wait can be 90 minutes while the old API answers. When the API
   gives no healthy answer for 3 minutes, or the time ends, `live` points `latest` at the previous image and deploys again. Then `infra/cloudflare/site-deploy.mjs` runs `wrangler deploy` for the Worker
   `cogore-site` and for the email Worker `cogore-email`. The smoke tests end the job.

A failed step stops the deploy, and the workflow run fails. Compose stops the old `api` and
`worker` before `migrate` finishes, so a migration that fails stops the API for some minutes, until
the previous image runs again. Before a release, lock its new migrations with
`node tools/migration-lock.mjs`. The build refuses a migration that is not locked, because the
database refuses a file whose bytes changed after it ran. When the site step fails, the previous site version stays on
Cloudflare; the new API works with it, because migrations are expand-only (`docs/release.md`).

### Settings on GitHub

The environment `deploy` can be used only by the branch `main`:

| Name | Kind | Value |
|---|---|---|
| `CLOUDFLARE_API_TOKEN` | secret | A Cloudflare token that edits only the Workers `cogore-site` and `cogore-email` and the Worker routes of the zone `cogore.com` |
| `DOKPLOY_DEPLOY_HOOK` | secret | The deploy webhook of the Compose service `cogore`. It can only start a deploy. |
| `CLOUDFLARE_ACCOUNT_ID` | variable | The Cloudflare account |

The build settings are repository variables: `PUBLIC_ACCOUNTS`, `PUBLIC_CHALLENGES`,
`PUBLIC_TURNSTILE_SITE_KEY`, `PUBLIC_SOURCE_URL` and `WRANGLER_VERSION` (default 4.42.0). They
are public values.

## Build

`infra/compose/Dockerfile` stages:

- `toolchain`: Rust 1.99.0 with the components and targets of `rust-toolchain.toml`.
- `build`: `cogore-api` and `cogore-worker` (release profile), one Cargo run.
- `site-tools`: Node 22, pnpm 12.11.2, Binaryen and wasm-bindgen-cli
  (`tools/setup.mjs`). It changes only with `Cargo.lock` or the tool pins.
- `site-build`: `pnpm install`, then `tools/release-build.mjs --target prod` (simulator
  WASM, content packs with the Rust content tool, page images, Astro build) and
  `tools/release-check.mjs`.
- `site` and `programs`: only the built site, and only the two programs. A named build context
  replaces each one. `release-image.yml` does this, so that both build at the same time.
- `release`: the image of the stack.

So `docker buildx build -f infra/compose/Dockerfile --target release .` also makes the whole
image on one machine, without GitHub.

`infra/compose/Dockerfile.dockerignore` replaces the root `.dockerignore` for this
Dockerfile. It keeps `.git` and `Cargo.toml` (the content tool finds the project root with
it) and drops every `target` folder, `node_modules`, `.local` and every `.env` file, so no
secret enters the build.

On one machine, cache mounts keep the Cargo registry, the Rust target folder (`cogore-target`)
and the pnpm store between builds. Every Cargo command uses the one target cache with
`sharing=locked`, so only one Cargo build runs at a time. Cargo compares file times with
the cached target folder, so each Cargo step first gives all source files a new time: an old
file time in the build context can never give a stale program. The heavy steps run with
`nice -n 19` and `ionice -c 3`, so other programs on that machine go first. The build arguments
`CARGO_BUILD_JOBS` and `COGORE_NODE_MEMORY_MB` limit the compiler jobs and the Node heap. The
last link of the two programs (thin LTO, one codegen unit) needs about 7 GB of memory.

## Site on Cloudflare Workers

`infra/cloudflare/wrangler.jsonc` sets:

- `assets.directory`: the release build. The deploy gives `--assets <dir>`.
- `html_handling: drop-trailing-slash`. Astro uses `build.format: "file"` and
  `trailingSlash: "never"`, so `/map` serves `map.html`, and `/map/` and `/map.html`
  redirect to `/map`. The Worker makes the 307 of the asset layer a 308.
- `not_found_handling: 404-page`. A missing path gets `404.html` with status 404.
- `run_worker_first`: every address, except the files that pages load (`/_astro/*`, `/packs/*`,
  `/icons/*`, `/og/*` and a few more). `worker.test.mjs` keeps the list equal to `worker.mjs`.
  The Worker sends the pages that the API fills to `API_ORIGIN`: `/u/*`, `/daily`, `/daily/*`,
  `/s/*`, `/embed/*`, `/d/*` and the same paths after each locale prefix. It reads the rest from
  the static files, so `_headers` still applies. A page view is one Worker request.
- Environments: `staging` (`staging.cogore.com`, API `https://staging-api.cogore.com`,
  preview URLs on) and `production` (`cogore.com`, API `https://api.cogore.com`).
- An empty `API_ORIGIN` makes a static-only site (`PUBLIC_ACCOUNTS=off`).

The Worker passes the API response through with no change. The API sets the CSP with a
nonce on those pages, and HSTS, `Cross-Origin-Opener-Policy` and `Permissions-Policy` with
the site values (`crates/api/src/http/security.rs`). The Worker sets `X-Forwarded-Host`.
For a subrequest in the same zone, Cloudflare keeps the visitor address in
`CF-Connecting-IP`.

Cloudflare Web Analytics is off for the zone `cogore.com`. Keep it off: the CSP blocks its
script, and the site counts visits with our own service (`docs/privacy/analytics.md`). Do not use `Cache-Control: no-transform` to stop it: the CDN
then also stops compressing the pages and scripts.

### Markdown copies and wrong addresses

`apps/web/markdown-pages.mjs` runs after the build. It writes a Markdown copy of each page that
search engines may list (`/lessons/adamw` has `/lessons/adamw.md`, the home page `/index.md`) and
`page-index.json`, the words of all pages. `search-index.json` has the words of their texts, for
the MCP server. The build fails when a page has no H1 or a copy above
50 KB. `data-no-copy` on an element leaves a live part of a page out of its copy.

The Worker (`infra/cloudflare/pages.mjs`) sends the copy to a client with `Accept: text/markdown`.
For an address with no page it does one of these:

- a redirect (301, kept for one day) when the words of the address name one page, for example
  `/lesson/adamw`, or when the address is in `ALIASES`;
- status 404 with up to 10 pages that share words with the address. A client that does not ask
  for HTML gets this list as Markdown.

Each month, take the most frequent 404 paths of agents from Micaforge (site 58) and add those with
a clear page to `ALIASES`.

### MCP server

`https://cogore.com/mcp` is an MCP server for AI assistants: read-only, with no key and no state. The
site Worker answers it (`packages/study/src/mcp`), so it deploys with the site. It finds pages with
`page-index.json` and `search-index.json` of the build, reads the Markdown copies and draws drills
from `packages/study/src/drill`. The site smoke test calls it after each deploy.

The Worker imports these two folders of `packages/study`. `site-deploy.mjs` copies them for Wrangler
(`SOURCES`). Add a folder there when the Worker imports from another one.

The names of the tools and of their arguments are public. Add new ones, and never rename one. The
plugin for coding agents is in
[loruorg/cogore-agent-plugin](https://github.com/loruorg/cogore-agent-plugin).

### Response headers on Workers static assets

Workers static assets read `_headers` from the assets folder (the build fills it from
`apps/web/public/_headers`). Known rules and limits:

- `_headers` applies only to static files. It does not apply to the pages that the
  Worker forwards to the API. The API sets the headers of those pages.
- At most 100 rules, and at most 2,000 characters in one header line.
  `tools/release-check.mjs` fails above these limits. The CSP line is about 720
  characters now; each new inline script hash adds about 55.
- `! Name` removes a value from an earlier rule. A second value for the same name joins
  with a comma, so always remove a CSP before you set another one.
- Check after the first deploy that `/_headers` and `/release.json` give the expected
  result: `_headers` must not be served; `release.json` is public on purpose.

### IndexNow

After the production site is live, `site-deploy.mjs` compares the sitemaps from before and after the
deploy and sends the new pages and the pages with a later `lastmod` to IndexNow. The public key
is the file `apps/web/public/<key>.txt`. A failure only writes a log line. A page has a `lastmod`
only when its source has a date; the build day is never a `lastmod`.

### CORS of the public bucket

The pages read packs and images of `cdn.cogore.com` with `fetch`, so the R2 bucket
`cogore-public` needs a CORS rule. Without it, `/daily` shows "This Daily is unavailable". The
rule is in `infra/cloudflare/r2-cors.json` (any origin, `GET` and `HEAD`; the bucket holds only
public files). Set it again after a change of the file or of the bucket:

```sh
npx wrangler@4.42.0 r2 bucket cors set cogore-public --file infra/cloudflare/r2-cors.json
npx wrangler@4.42.0 r2 bucket cors list cogore-public
```

## Email

App email goes out through Cloudflare Email Service: sign-in codes and links, step-up
codes, recovery and security notices, the deletion notice, reminders, friend notices and
digests. The sender is `play@mail.cogore.com`. `cogore.com` is the Zoho domain: mail to it
(for example `contact@cogore.com`) stays on Zoho, and app mail from it would show an
unauthenticated sender. So app mail uses the sending subdomain `mail.cogore.com`, and the
Zoho records do not change.

The API and the worker send each message to the Worker `cogore-email`
(`infra/cloudflare/email`) at `POST https://mailer.cogore.com/v1/send`. The Worker sends
it with its `send_email` binding. Cloudflare docs:
https://developers.cloudflare.com/email-service/api/send-emails/workers-api/

### Protocol and safety

- Headers: `x-cogore-timestamp` (Unix seconds) and `x-cogore-signature`:
  `v1=` and the hex HMAC-SHA256 of `v1:<timestamp>:<body>` with `EMAIL_WORKER_SECRET`.
  The protocol comment is at the top of `infra/cloudflare/email/send.mjs`.
- The Worker refuses a time more than 5 minutes off, a wrong signature, a sender that is
  not in `ALLOWED_SENDERS` (`mail.cogore.com` addresses only), an unknown field, more than one
  recipient, a header line break, and a body over 256 KiB. The binding has the same
  sender list (`allowed_sender_addresses`), so Cloudflare also refuses other senders.
- Each message has a random id. The Durable Object `SendLog` keeps each id for 15
  minutes. A replay or a retry with the same id gets the first message id and sends
  nothing.
- The API waits at most 6 seconds for one attempt and makes at most 3 attempts. It tries
  again after a network error, 409, 429, 503 or 504, with the same id. A suppressed or
  rejected recipient gives "Email address is invalid."
- No log line holds an address, a subject or a body. The Worker logs only fixed event
  names and error codes.

### Settings

| Where | Name | Value |
|---|---|---|
| Compose file (API and worker) | `EMAIL_PROVIDER` | `cloudflare` |
| Dokploy | `EMAIL_FROM` | `Cogore <play@mail.cogore.com>` |
| Dokploy | `EMAIL_WORKER_URL` | `https://mailer.cogore.com`. An origin only. |
| Dokploy | `EMAIL_WORKER_SECRET` | 32 random bytes in base64url. |
| Worker secret | `EMAIL_WORKER_SECRET` | The same value. |
| Worker variable | `ALLOWED_SENDERS` | `play@mail.cogore.com` (in `wrangler.jsonc`). |

Outside development the API and the worker do not start when `EMAIL_WORKER_URL` is not an
HTTPS origin or the secret is short or a sample value
(`crates/common/src/config/email.rs`). Local development keeps `EMAIL_PROVIDER=smtp` with
Mailpit (`docker-compose.dev.yml`). The production stack has no SMTP account. The backup
service sends its alert email through the same Worker (`infra/postgres/bin/cogore-backup-lib`).

### DNS records

Keep the Zoho records as they are: the root MX and SPF records, the Zoho DKIM record and
the `contact@cogore.com` alias. Do not turn on Email Routing for `cogore.com`: it puts
Cloudflare MX records on the root and stops Zoho from receiving.

Email Sending has only the subdomain `mail.cogore.com` (onboarded with the API on
2026-10-14, sending subdomain id `26ffe069ae8740f78aea18b2ae096fdb`). The root
`cogore.com` is not onboarded. The return path is `cf-bounce.mail.cogore.com` and the
DKIM selector is `cf-bounce`
(https://developers.cloudflare.com/email-service/configuration/domains/):

| Type | Name | Value |
|---|---|---|
| MX | `cf-bounce.mail.cogore.com` | `route1.mx.cloudflare.net`, `route2.mx.cloudflare.net`, `route3.mx.cloudflare.net` |
| TXT (SPF) | `cf-bounce.mail.cogore.com` | `v=spf1 include:_spf.mx.cloudflare.net ~all` |
| TXT (DKIM) | `cf-bounce._domainkey.mail.cogore.com` | `v=DKIM1; h=sha256; k=rsa; p=<key from Cloudflare>` |
| TXT (DMARC) | `_dmarc.mail.cogore.com` | `v=DMARC1; p=reject;` |
| TXT (DMARC) | `_dmarc.cogore.com` | `v=DMARC1; p=reject;` (Zoho mail) |

- SPF: the root record stays Zoho only (`v=spf1 include:zohomail.com ~all`). App mail has
  the return path `cf-bounce.mail.cogore.com` with its own SPF record, which aligns with
  `mail.cogore.com` under relaxed DMARC. Never make a second root SPF record.
- DKIM: app mail signs with `d=mail.cogore.com` (selector `cf-bounce`). Zoho signs with
  `d=cogore.com` and its own selector.
- DMARC: `mail.cogore.com` has its own record, so receivers use `p=reject` for app mail
  too. If a sender fails DMARC, receivers refuse its mail: check the headers of a test
  message from each sender after any DNS change.

### Operator steps

1. The account needs the Workers Paid plan. Email Sending to any recipient needs it
   (3,000 messages a month are included, then 0.35 USD for each 1,000).
   https://developers.cloudflare.com/email-service/platform/pricing/
2. Onboard the sending subdomain (done for `mail.cogore.com`) with the API
   (`zones/{zone}/email/sending/subdomains`) or in the dashboard (Compute, Email Service,
   Email Sending). Never onboard the root `cogore.com`. Check that the root MX still points
   to Zoho.
3. Keep email preview off (done: `preview_enabled` false). When it is on, it keeps each
   sent message, sign-in codes included, for about 7 days. Keep "Drop suppressed
   recipients" off.
4. Make one secret: `openssl rand -base64 32 | tr '+/' '-_' | tr -d '='`. Put it into
   the Worker
   (`wrangler secret put EMAIL_WORKER_SECRET --config infra/cloudflare/email/wrangler.jsonc --env production`)
   and into Dokploy as `EMAIL_WORKER_SECRET`. A deploy never changes the Worker secret.
5. The first deploy of the stack makes the custom domain `mailer.cogore.com` and the
   Durable Object `SendLog` (`site-deploy.mjs`). If the Worker secret does not exist yet, the
   API cannot send mail until step 4 is done.
6. Test with an outside address that is NOT a verified destination address of the
   account. One Cloudflare page says that a binding without limits sends only to verified
   addresses; the limits page says any recipient after onboarding. Check that the code
   arrives from `play@mail.cogore.com`, that the headers show `spf=pass`,
   `dkim=pass header.d=mail.cogore.com` and `dmarc=pass`, that the mail client shows no
   unauthenticated sender, and that `contact@cogore.com` still gets mail.
7. A new account starts with a low daily quota. When it is reached, the API answers
   "not ready" for sign-in mail. Ask Cloudflare for a higher limit before a launch.
   https://developers.cloudflare.com/email-service/platform/limits/

### Secret rotation

1. Put the new secret into the Worker as `EMAIL_WORKER_SECRET` and the old one as
   `EMAIL_WORKER_SECRET_PREVIOUS`. The Worker accepts both.
2. Set the new value in Dokploy and deploy.
3. Delete `EMAIL_WORKER_SECRET_PREVIOUS` from the Worker.

## Dokploy

All settings are in the Dokploy project `Cogore`, environment `production`. The
environment template with every variable is `infra/compose/.env.dokploy.example`.

### Database services

| Service | Setting | Value |
|---|---|---|
| Postgres | Docker image | `postgres:18` (the same major version as `infra/postgres`; `pg_dump` 18 needs server 18 or older) |
| Postgres | Database name | `cogore` (`POSTGRES_DB`) |
| Postgres | User and password | a new administrator (`POSTGRES_ADMIN_USER`, `POSTGRES_ADMIN_PASSWORD`) |
| Postgres | App Name | goes into `POSTGRES_HOST` |
| Postgres | External port | none |
| Postgres | Command | empty (the image entry point stays) |
| Postgres | Args | the 9 lines of `infra/postgres/dokploy/args.txt`, one argument per line (below) |
| Postgres | Volume mount | volume name `cogore-wal-spool`, mount path `/var/lib/cogore/wal-spool` |
| Postgres | File mount | mount path `/etc/postgresql/cogore/pg_hba.conf`, content of `infra/postgres/dokploy/pg_hba.conf` |
| Redis | Docker image | `redis:8` |
| Redis | Password | `REDIS_PASSWORD` (base64url characters only) |
| Redis | Command and args | command `/bin/sh`, args `-c` and `exec redis-server --requirepass "$REDIS_PASSWORD" --appendonly yes --maxmemory 1gb --maxmemory-policy noeviction` |
| Redis | App Name | goes into `REDIS_HOST` |
| Redis | External port | none |

The Postgres Args (one per line, exactly as in `infra/postgres/dokploy/args.txt`):

```text
postgres
-c
archive_mode=on
-c
archive_command=test ! -f /var/lib/cogore/wal-spool/%f && cp %p /var/lib/cogore/wal-spool/%f.part && sync /var/lib/cogore/wal-spool/%f.part && mv /var/lib/cogore/wal-spool/%f.part /var/lib/cogore/wal-spool/%f || cmp -s %p /var/lib/cogore/wal-spool/%f
-c
archive_timeout=240
-c
hba_file=/etc/postgresql/cogore/pg_hba.conf
```

- Postgres copies each finished WAL file into the volume `cogore-wal-spool` at least every
  4 minutes. It needs no network and no key. If the copy fails, Postgres keeps the WAL file
  and tries again.
- The Compose stack mounts the same volume (external volume `cogore-wal-spool`).
  `wal-spool-init` gives it to the postgres user (uid 999) on each deploy; `backup` uploads
  the spool every minute and takes a base backup every 7 days.
- The `pg_hba.conf` file mount keeps the rules of the official image and allows the
  replication protocol (base backups) only for `cogore_backup` from `10.0.1.0/24`. If the
  `dokploy-network` subnet differs, change that line.
- After a change of the Args or the mounts, redeploy the Postgres service (a restart is
  needed for `archive_mode`). Then deploy the Compose service.
- Check: `SHOW archive_mode` is `on`, and `SELECT archived_count, failed_count FROM
  pg_stat_archiver` counts up after `SELECT pg_switch_wal()` with `failed_count` 0.

The Dokploy database services are on `dokploy-network`. The Compose services reach them
by App Name. The application roles are not made in Dokploy: `db-bootstrap` makes them
with the administrator on each deploy, and gives `cogore_backup` the `REPLICATION` right.

### Compose service `cogore`

| Setting | Value |
|---|---|
| Source | GitHub provider, repository `loruorg/cogore`, branch `main` |
| Compose path | `infra/compose/docker-compose.dokploy.yml` |
| Compose type | Docker Compose (not Stack) |
| Auto deploy | on, watch path `.dokploy-deploy` (the deploy comes from `deploy.yml`) |
| Custom command | none (the default `up -d --build --remove-orphans`) |
| Isolated deployment | off (the stack must join `dokploy-network`) |
| Environment | every line of `infra/compose/.env.dokploy.example` with real values |
| Domain | none in Dokploy: the `api` service labels in the Compose file make the route for `api.cogore.com` (HTTPS, Cloudflare edge addresses only) |

- GitHub sign-in is on when both `GITHUB_CLIENT_ID` and `GITHUB_CLIENT_SECRET` are set. One
  value without the other stops the API and worker (configuration error). They come from the
  OAuth app "Cogore" of the organization `loruorg` (Settings, Developer settings, OAuth Apps),
  with the one redirect address https://api.cogore.com/v1/auth/github/callback, no wildcard and
  no device flow. The API asks for the scope `user:email` only. To change the secret, make a new
  one in the app, set it, redeploy, then delete the old one. Local tests use a stand-in for
  GitHub (`crates/api/tests/auth_http.rs`), so there is no app for development.
- `TRUSTED_PROXY_CIDRS` is the subnet of `dokploy-network` on the server: `10.0.1.0/24`. Check
  it with
  `docker network inspect dokploy-network --format '{{(index .IPAM.Config 0).Subnet}}'`.
  Do not add Cloudflare ranges here: the API sees Traefik as the TCP peer.
- Port 9090 (`/metrics`) has no domain. Containers on the stack network and on
  `dokploy-network` can reach it.
- Service names on `dokploy-network` (`api`, `worker`, `migrate`, `backup`, the one-shot
  names) are DNS names on that shared network. The stack itself uses the App Names of
  the databases and `api` on its own network only.
- Do the origin protection steps in `docs/runbooks/origin-protection.md`.

### Database passwords

The Compose file builds the database and Redis URLs from the parts. Make each password
with `openssl rand -base64 32 | tr '+/' '-_' | tr -d '='` (base64url, safe in a URL).
A changed `POSTGRES_OWNER_PASSWORD`, `POSTGRES_APP_PASSWORD` or `POSTGRES_BACKUP_PASSWORD`
takes effect at the next deploy: `db-bootstrap` sets it before the other services start.

### Postgres and Redis restarts

The API and the worker continue after a restart of the Postgres or Redis service:

- The Postgres pool tests each connection before use and opens new connections.
- The shared Redis connection (`crates/common/src/redis_conn.rs`) connects again by
  itself. A lost connection starts a series of up to 7 attempts, 0.1 to 2 s apart; when a
  series fails, the next command starts a new one. A connection that gives no reply for
  3 s is replaced, because a moved container does not reset the old connections.
- `/readyz` gives 503 while Postgres or Redis is away, and 200 again a few seconds after
  both are back. Then Traefik routes to the API again.
- The worker writes its heartbeat only while its loop runs and Postgres and Redis answer,
  so `cogore-worker health` fails while one of them is away.
- The last guard: when the API is not ready, or the worker is not healthy, for 5 minutes,
  the process stops with an error. The restart policy (`unless-stopped`) starts it again.

To check this on a machine with Docker, build `cogore-api` and `cogore-worker`, then run
`node tools/storage-restart-check.mjs --bin <program folder>` (add `--exit` for the
5-minute guard). It uses its own containers and free ports.

## GitHub

All workflows of this repository run on GitHub-hosted runners, which are free for a public
repository. Never add a self-hosted runner here: a pull request from a fork could run code on
it. `infra/compose/config.test.mjs` checks the workflows.

| Workflow | When | What |
|---|---|---|
| `deploy.yml` | push to `main`, by hand | builds the images, deploys the API on Dokploy and the site on Cloudflare |
| `agreement.yml` | new, edited, reopened or updated pull request | checks the agreement in the description |
| `check.yml` | pull request, push to `main`, by hand | study checks, lint, release tools and the applicable builds and tests |
| `check.yml` | pull request, by hand, weekly | dependency and secret scans |
| `check.yml` | by hand, weekly | full browser suite with local services |
| `site-preview.yml` | from Check for a full pull request build | checks the staging site. Only branches in this repository can upload a preview. |
| `triage.yml` | after a pull request check | labels changed paths and links the study preview |
| `codeql.yml` | push to `main`, code changes in pull requests, weekly | scans workflows, JavaScript, TypeScript, Python and Rust |
| `release.yml` | tag `v*` | version check, production image to GHCR (SBOM, provenance). No deploy. |
| `release.yml` | by hand, `deploy` on | images, then staging and production deploys of an image stack (`docker-compose.prod.yml`) |
| `release-image.yml` | from `deploy.yml` and `release.yml` | release image to GHCR |
| `postgres-image.yml` | from `deploy.yml`, by hand | Postgres image with backup tools, when `infra/postgres` changed |

A pull request that changes only lesson, path, course or case YAML runs the study tests,
checks the content links and runs the changed lesson examples. It also runs the lint,
security, workflow and release tool checks. All other pull requests, manual runs and pushes
to `main` build the simulator and packs, run the web and Rust checks and test the API.
The weekly run builds the browser fixtures and checks dependencies and secrets.

Check the `packs` job for a cache miss. The web tests and browser build use the same
development packs. The release build needs its own packs because they contain the public host.
Each API test group has its own database. Browser shards share one set of fixtures.
The controller runs the account, offline and queue tests in order.

Run `bash .github/scripts/sync-labels.sh` after you change the label list.
The label job reads the scripts from the default branch. It never runs code from a fork.
Keep its write permission separate from the jobs that run examples and tests.

The main branch rules block deletion and force pushes. Administrators can push directly.
Other changes need a pull request, resolved conversations, "Contributor agreement" and
"Contribution checks". A direct push starts the deploy without waiting for Check.

`release.yml` with `deploy` on is for a stack that runs release images. Its deploy step
(`tools/release-deploy.mjs`) changes only `COGORE_IMAGE_REPOSITORY` and
`COGORE_IMAGE_SHA256` and refuses the service `cogore`. Its environments
(`staging`, `production`) need `CLOUDFLARE_API_TOKEN`, `DOKPLOY_API_KEY`,
`CLOUDFLARE_ACCOUNT_ID`, `DOKPLOY_URL` and `DOKPLOY_COMPOSE_ID`. The `preview` environment
needs `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID`.

The secret `FORBIDDEN_TERMS` (repository) is the word list of the copy check, one term on each
line. GitHub gives no secret to a pull request from a fork, so the check then skips the list and
the run on `main` uses it.

## Staging (not set up)

There is no staging stack now. To add one later:

1. Make a second Dokploy environment `staging` with its own Postgres and Redis services.
2. Add a Compose service with the same Compose path and a staging branch (or the same
   branch with auto deploy off).
3. Add a workflow that calls `release-image.yml` with `target: staging`, and set
   `COGORE_STAGE=staging`, the staging hosts, new keys and passwords, and the backup
   prefix `staging`. `site-deploy.mjs` deploys the `staging` environments of both
   Workers (`staging.cogore.com`, `staging-mailer.cogore.com`) for such a build.
4. Add the domain `staging-api.cogore.com` to its `api` service.

## Smoke tests

`deploy.yml` runs them after each deploy. By hand, or from a monitor:
`node tools/release-smoke.mjs api --api https://api.cogore.com --revision <sha>` waits
(with `--wait`) until `/healthz` reports the revision, then checks `/readyz`, the API security headers
and a 404. `node tools/release-smoke.mjs site --site https://cogore.com --api https://api.cogore.com --revision <sha>`
waits until `/release.json` reports the revision, then checks the home page (CSP with
hashes, HSTS, no local host), the content version, a 404, a trailing
slash redirect, and `/daily` through the Worker when accounts are on.

## Logs

The services write JSON lines to stdout. The Compose file uses the Docker `local` log
driver with a size cap for each container, so `docker logs` and the Dokploy log view
work and the server needs no host change. The limit is 14 days (the privacy
notice).

Docker rotates logs by size only. A size cap gives a time limit only when the service
writes at least a fixed volume. Each long-running service does, so the cap holds at most
14 days of lines. Measured on the test stack with no users (2026-10-14):

| Service | Cap (`max-file` x `max-size`) | Fixed minimum volume | Oldest line at that minimum |
|---|---|---|---|
| `api` | 3 x 8 MB = 24 MB | `/readyz` health check every 10 s: 8,640 request lines a day, about 227 bytes each: 1.85 MB a day | about 13 days |
| `worker` | 2 x 3 MB = 6 MB | scheduled jobs: about 2 "Job finished" lines a minute: 0.53 MB a day | about 11 days |
| `backup` | 2 x 100 KB = 200 KB | `backup.alive` every 10 minutes: 144 lines a day: about 21 KB a day | about 9.5 days |
| one-shot services | 2 x 100 KB | a few lines on each deploy, no personal data | until the container is made again |

- More traffic writes more lines, so the logs cover fewer days. At 100,000 API requests a
  day (about 23 MB a day), the `api` cap holds about one day.
- The `local` driver stores more bytes than the text, so the real time is shorter than the
  table.
- A deploy with a new image makes the `api`, `worker`, `adopt-content` and `migrate`
  containers again and deletes their old logs. `db-bootstrap`, `predeploy-backup` and
  `backup` change only with `infra/postgres`; their lines hold role names, object names
  and times, no personal data.
- If the health check interval, the job schedule or the log format changes, measure again
  (`docker logs <container> | wc -c` over one hour) and keep cap / daily minimum under
  14 days.

## Metrics and alerts

`METRICS_BIND=0.0.0.0:9090` serves `/metrics` (Prometheus text) on the internal networks.
`infra/prometheus/alerts.yml` has the alert rules. See
`docs/runbooks/incident.md` for what to do when an alert fires.

| Metric | Use |
|---|---|
| `cogore_http_requests_total{method,route,status}` | request rate and 5xx rate per route |
| `cogore_http_request_duration_seconds` | p99 per route |
| `cogore_jobs{state}`, `cogore_jobs_oldest_due_seconds` | job queue depth and delay |
| `cogore_llm_spent_usd`, `cogore_llm_budget_usd` | model spend against the daily budget |
| `cogore_daily_ready{day}` | daily level ready for today and tomorrow |
| `cogore_database_up`, `cogore_database_bytes` | database reachable and its size |
| `cogore_build_info{version,revision}` | the running release |

The backup service logs each failure, sends an alert email through the email Worker, fails
its health check, and can ping a dead-man switch (`BACKUP_HEARTBEAT_URL`) after each
nightly dump. Disk use of the host needs a node
exporter or the Dokploy monitor; Cogore does not export it.

## Backups

The Dokploy Postgres service archives WAL into the volume `cogore-wal-spool` (see
"Database services"). The `backup` service uploads the WAL every minute, takes a base
backup every 7 days and a dump every night after 02:00 UTC; `predeploy-backup` makes a dump
before each migration. All objects are age-encrypted and go to the B2 bucket
`cogore-backups` under `prod/`. They expire after 30 days. RPO 5 minutes, point-in-time
restore: `docs/runbooks/backup-restore.md`.

A failure sends an alert email through the email Worker (signed like the API mail) from
`play@mail.cogore.com` to `BACKUP_ALERT_EMAIL` (default `contact@cogore.com`), at most once
per hour for each kind, and fails the health check of `backup`.

Bucket settings (Backblaze B2): private; lifecycle "keep only the last version" (a
deleted object must not stay as an old version past 30 days); an application key only
for this bucket with list, read, write and delete. Endpoint
`https://s3.<region>.backblazeb2.com`, `BACKUP_S3_REGION` the region of the bucket,
`BACKUP_S3_PROVIDER=Other`.

## First production deploy (checklist)

1. Do the steps in "First operator steps" and "Email".
2. Make the age key pair for backups (`docs/runbooks/backup-restore.md`, "Keys").
3. Make the Dokploy project, the two database services (Postgres with its Args, volume
   mount and file mount) and the Compose service as in "Dokploy". Deploy the database
   services. Fill the Environment tab of the Compose service. Do not deploy it yet.
4. Make the GitHub environment `deploy` with its settings (see "Settings on GitHub"), the R2 token, the Turnstile widget and the B2 bucket and key. The GitHub
   OAuth app is optional (see "Compose service `cogore`").
5. Put `EMAIL_WORKER_SECRET` into the email Worker (Email, step 4). If the Worker does
   not exist yet, run the first deploy, then put the secret.
6. Deploy. Check the deploy log: `db-bootstrap`, `wal-spool-init`, `predeploy-backup` and
   `migrate` and `release-done` exit 0. The job `live` of the workflow passes.
7. Run the smoke tests. Check the bucket: a dump under `prod/dump/`, a base backup under
   `prod/base/` and WAL files under `prod/wal/` (`cogore-restore list`).
8. Do one restore drill (`docs/runbooks/backup-restore.md`) in the same week.

## Open items

- Content: until a complete content pack exists, `deploy.yml` ships the partial pack
  (`allow_partial_content`, a maintainer decision, `docs/release.md`).
- The API does not start with the full development pack now: "Path levels require a
  checked deployment manifest." (`crates/api/src/content.rs`). The pack holds the Path
  challenge stages (`trading-link`, `training-cluster`) and its manifest has no `path`
  section. Until the content build or the API changes, set `COGORE_DEV_CHALLENGES` to the
  development challenges without these two (not yet tested with this setting).
- `docs/privacy/subprocessors.md` must name Backblaze B2 as the backup store.
