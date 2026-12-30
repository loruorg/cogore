# Subprocessors

From the code and configuration on 2026-12-28. Names in `[BRACKETS]` are placeholders: the
operator fills them in and signs a data processing agreement (DPA) before launch. Update this file
before a new vendor gets personal data. The privacy page names kinds of companies only.

| Vendor | Service | Personal data | Where set in code | Location | Transfer tool | DPA |
|---|---|---|---|---|---|---|
| Cloudflare, Inc. | DNS, proxy, WAF, rate limits; site hosting (Workers static assets) | IP address, request metadata of every visitor | `infra/`, `apps/web/public/_headers` | global edge, US company | DPF or SCCs | `[sign]` |
| Cloudflare, Inc. | R2 object storage: `cogore-private`, `cogore-public` (`cdn.cogore.com`) | board documents, exports, share images | `R2_*`, `PUBLIC_CDN_URL` | `[R2 location hint]` | DPF or SCCs | same |
| Cloudflare, Inc. | Turnstile bot check | browser signals, IP (`remoteip`) | `TURNSTILE_SECRET`, `TURNSTILE_VERIFY_URL`, `apps/web/src/features/auth/Turnstile.tsx` | global | DPF or SCCs | same |
| Backblaze, Inc. | B2 cloud storage (S3-compatible API): encrypted backups in the private bucket `cogore-backups` (WAL, base backups, dumps; 30 days) | full database (age-encrypted before upload; Backblaze has no key) | `BACKUP_S3_*`, `infra/postgres` | `[B2 region]`, US company | DPF or SCCs | `[sign]` |
| `[HOSTING PROVIDER]` | servers for API, worker, Postgres, Redis (Dokploy runs the containers) | all server data | `infra/compose/docker-compose.dokploy.yml` | `[country]` | `[tool if outside EEA]` | `[sign]` |
| Cloudflare, Inc. | Email delivery: Worker `cogore-email` and Email Service (Email Sending) send all app email. No other email vendor. | email address, code or link, notice text, handles in friend digests. Bounce and complaint suppression list; delivery events in the Activity log. | `EMAIL_PROVIDER=cloudflare`, `EMAIL_WORKER_*`, `infra/cloudflare/email` | global, US company | DPF or SCCs | same |
| Zoho Corporation | Mailbox for `cogore.com`: receives mail to `contact@cogore.com` (privacy requests, support, press) and sends the replies. It sends no app email. | sender address and name, message text and attachments, the replies | MX, SPF and DKIM records of `cogore.com` (`docs/deploy.md`, "Email"); not in the code | US data center | DPF or SCCs | `[sign]` |
| OpenRouter, Inc. | LLM gateway: Jev moderation decisions; chat models for daily levels, translation, coach hints and code practice review | Jev: the text under review after the local PII filter. Code practice review (opt-in, consent): the code, notes and debrief answers that the player uploads, after the local PII filter. Other chat calls: no personal data. | `OPENROUTER_*`, `JEV_*`, `crates/llm` | US | DPF or SCCs | `[sign]` |
| `[MODEL PROVIDERS behind OpenRouter]` | model inference with zero retention | as OpenRouter | the settings of the deployment | `[list]` | via OpenRouter | via OpenRouter |

## Our own services

- Micaforge (`api.micaforge.com`): visit statistics, run by the same company on servers in Germany
  (netcup). It gets the IP address and user agent of a visit and stores neither. See
  `analytics.md`.

## Not processors

- GitHub, Inc.: an independent controller. It acts for the person who chooses GitHub sign-in.
  Cogore receives the GitHub user id, login and primary verified email. The access token is not
  kept.
- Discord, Inc.: an independent controller for the Cogore server and the connection that a person
  starts. Cogore receives the user ID, name and picture, keeps the ID and revokes the access token
  at once.
- GitHub Container Registry: holds images only, no personal data.
- Web push services: not used. No route writes `push_subscriptions`.

## No sale and no sharing

Cogore does not sell personal data and does not share it for cross-context behavioral
advertising. There is no outside analytics vendor, ad network or third-party tracker.

## Open items for the operator

1. Fill in the hosting provider, the B2 region of `cogore-backups` and the model providers.
2. Sign each DPA. Record the date and the transfer tool here.
3. Confirm the Cloudflare zone settings: bot management cookies (`__cf_bm`), log retention.
   For Email Sending, turn off "Enable email preview" (on by default; it keeps each sent
   message, sign-in codes included, for about 7 days). See `docs/deploy.md`, "Email".
4. Confirm that the OpenRouter account has "zero data retention" and "no training" on. Jev
   requests do not send `provider.data_collection: "deny"` today (see `dpia-screening.md`).
5. Zoho keeps the mailbox of `contact@cogore.com`. Set a period for old mail (proposal: delete
   request mail with the request log after 3 years, `dsar-runbook.md`).
