# Incident

Use this page when an alert fires (`infra/prometheus/alerts.yml`, backup email) or a
player reports an outage.

## First 15 minutes

1. Write the start time (UTC) and the symptom in a new incident record.
2. Find the scope: site, API, daily, accounts, or backups.
3. Check the health:
   - `curl https://api.cogore.com/healthz` (process, version, revision)
   - `curl https://api.cogore.com/readyz` (Postgres and Redis)
   - `curl https://cogore.com/release.json` (site release)
   - Dokploy: service health and logs of `api`, `worker`, `postgres`, `redis`, `backup`.
4. If the last release is the cause, roll back (`docs/runbooks/rollback.md`).
5. If personal data can be exposed, follow `docs/privacy/breach-runbook.md` at once. The
   72-hour notice clock starts when you know.

## By alert

| Alert | First action |
|---|---|
| `CogoreApi5xxRate` | Logs of `api` by `request_id`. Check `/readyz`. Roll back if it started with a release. |
| `CogoreApiDown` | Dokploy: is `api` running and healthy? Restart it. Check the host disk and memory. The API and the worker restart by themselves after 5 minutes without Postgres or Redis (`docs/deploy.md`, "Postgres and Redis restarts"). |
| `CogoreDatabaseDown` | `postgres` logs. Disk full? Do not delete WAL by hand; free other space. |
| `CogoreDailyNotReady` | `worker` logs, job `daily.*`. The site shows a reserve level when the pipeline fails. |
| `CogoreLlmBudget80` | Check spend per purpose. Lower `LLM_DAILY_BUDGET_USD` if it is abuse. |
| `CogoreJobQueueLate` | `cogore-worker health`, worker logs, then restart the worker. |
| `CogoreHostDisk80` | Find the large volume. Check that the backup service uploads the WAL spool. |
| Backup email | `docs/runbooks/backup-restore.md`. Fix within 24 hours: the RPO depends on it. |

## Stop the bleeding

- Turn off a feature at the edge: a Cloudflare WAF custom rule can block one API path.
- Turn off model calls: set `LLM_DAILY_BUDGET_USD=0` and deploy.
- A leaked key: `docs/runbooks/key-rotation.md`, "A leaked key".

## After the incident

Write within 5 working days: timeline, cause, effect on players (how many, how long),
what worked, what to change. Link the fix. Keep the record with the release notes. Do not
put personal data in the record.

## Contacts

- Maintainer: the alert email address.
- Security reports: `contact@cogore.com` (`SECURITY.md`).
