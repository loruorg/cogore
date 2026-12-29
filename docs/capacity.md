# Capacity

Production has no fixed host size. Record the host cost per 1,000 daily
players here after each load test. This page has no measured value yet.

## Load test record

| Date | Release | Host (vCPU, RAM, disk) | Players simulated | Requests/s | p99 API ms | 5xx % | Postgres CPU % | Redis MB | Cost per month | Cost per 1,000 daily players |
|---|---|---|---|---|---|---|---|---|---|---|
| | | | | | | | | | | |

## What to measure

- The hot routes: `GET /v1/daily/today`, `POST /v1/runs` (verification, 60 s limit),
  `POST /v1/hints`, share pages `/s/*`, WebSocket sync.
- `cogore_http_request_duration_seconds` p99 per route, `cogore_jobs_oldest_due_seconds`,
  `cogore_database_bytes`, Redis `used_memory` against `maxmemory 1gb`.
- Host disk use, including the `wal-spool` volume.

## Limits that apply before a host limit

- Rate limits.
- `LLM_DAILY_BUDGET_USD` (default 0 in production).
- Redis `maxmemory 1gb` with `noeviction`: writes fail when it is full.
- Workers static assets: 20,000 files and 25 MiB per file (checked by `tools/release-check.mjs`).

## Scale steps

1. Add `api` replicas. Set `SYNC_INTERNAL_URL` and `SYNC_INTERNAL_PEERS` for document affinity.
2. Add `worker` replicas for job throughput. One leader runs the cron work.
3. Move Postgres to a larger host or a managed service. Keep the backup service.
