# Worker

The worker claims due Postgres jobs with `FOR UPDATE SKIP LOCKED`. Each claim gets a new lease ID and a 60-second lease. The worker renews the lease every 20 seconds. An old worker cannot complete a job after another worker claims it.

Supported jobs:

- `account.delete`: checks the exact deletion request and seven-day grace period. A cancelled request does not delete the account. Object removal is queued in the same transaction.
- `storage.delete`: deletes one private or public object, then removes its export record. A missing object is a successful repeat operation.
- `storage.delete_unclaimed`: removes a staged run upload only when no committed run uses its key.
- `cleanup`: removes expired auth records, completes due account deletions, queues expired exports, and removes rooms closed for more than 30 days.
- `sync.delete`: checks that the board is deleted, removes its Redis stream, and blocks late appends.
- `daily.generate`: selects a slot seven days ahead, then checks structured output with native simulation and Jev gates. A completed rejected attempt counts toward the three-attempt limit. Transient provider errors retain the attempt state and retry for at most two hours.
- `daily.requeue`: retries failed future dates at 04:00 UTC, at most three times per date.
- `daily.translate`: uses the shared bounded translation helper, the real glossary, and Jev for generated text. Committed reserve texts need no provider call. Failed outputs use English and keep review flags. It writes public packs and real SVG/PNG images before it marks the daily ready.
- `daily.fallback`: selects an unused reserve and runs the same native checks.
- `daily.publish`: publishes a ready daily at its UTC date and warms Redis.

The main process schedules one cleanup job per UTC day. Failed operations retry after 30, 60, and 120 seconds by default. Invalid payloads and unsupported job types fail at once. The database retains failed jobs for inspection. Logs and `last_error` do not contain object URLs, tokens, or provider error bodies.

Run with the same DATABASE_URL and R2 settings as the API. `cargo run -p cogore-worker -- --once` processes at most one due job. The normal command keeps polling. On shutdown, an incomplete job becomes available after its lease expires.

Integration checks need real Postgres and local S3-compatible storage with both Cogore buckets. Set TEST_DATABASE_URL, TEST_S3_ENDPOINT, TEST_S3_ACCESS_KEY_ID, and TEST_S3_SECRET_ACCESS_KEY. Run `cargo test -p cogore-worker --features integration-tests --test cleanup -- --test-threads=1`. The tests create their own databases and objects. They check concurrent claims, lease recovery, stale workers, retries, failed jobs, cleanup deduplication, account cancellation, account deletion, export expiry, and active data retention.

Other job types still need handlers. They return an explicit failed job until implemented.

Daily schedules are 03:00 UTC for generation, 04:00 UTC for failed-date requeue, 22:00 UTC for tomorrow's reserve check, and 00:00 UTC for publication. Schedule insertion and job completion are safe to repeat. Daily numbers use 2026-01-01 as day one. Native work is limited to 12,000 ticks, 500 parts, 1,500 links, and 30 checkpoints per candidate board sequence. Heavy source validation and simulation run outside the async worker task so lease renewal can continue.

Set CONTENT_PACK_PATH to the current private-mounted manifest and DAILY_SOURCE_PATH to the repository-shaped trusted source root. Its `packages/content` tree contains reference fixtures and the reserve pool. The worker checks that source levels and catalog match the manifest. Public content contains no general reference or naive solutions; declared Choose option boards remain public. Restart the worker when the selected content version changes.

GLOSSARY_PATH contains a JSON object keyed by locale. Without a locale glossary, the worker keeps English and records a review flag. PUBLIC_CDN_URL defaults to `https://cdn.cogore.com`; local tests use the local public bucket. Objects have hash keys, correct content types, and immutable cache headers. The default price ceilings are USD 2 per million input tokens, USD 10 per million output tokens, and USD 0.042 per million Jev input tokens. Set LLM_INPUT_PRICE_CEILING, LLM_OUTPUT_PRICE_CEILING, and JEV_INPUT_PRICE_CEILING when configured models need higher bounds.

Run the daily checks with `CARGO_BUILD_JOBS=4 cargo +stable test -p cogore-worker --features integration-tests --test daily -- --test-threads=1`. Use the same local database, Redis, and S3 test settings. The tests load a real built pack and checked source boards. Local provider fixtures check the request and gate paths; they do not prove live model quality. The real 30-level reserve pool and all 330 committed texts are checked by the worker tests. Use a pack built from the same source catalog; a stale public pack is rejected. External language QA, paid task calibration, daily admin UI, and full browser daily flows remain required work.

Daily administration and duplicate checks are covered by local end-to-end tests. The duplicate path compares only the five nearest past dailies. A `same` result with confidence at least 0.7 prevents publication. With low or missing confidence, the `same` probability must be at least 0.5 to reject the candidate. Tests check all three generation attempts and the reserve path with real stores and native simulation. Admin edits fence old work but preserve scheduled publish and fallback jobs.

`feedback.triage` uses the typed Jev client and the shared daily budget. Profile identity or private markers select local review before any provider call. Provider failure and missing confidence also select review. Writes require the current job lease and retries do not replace completed triage.

`code.debrief` and `code.grade` make one chat call each for a code practice session, with the `code_review` budget slice. The API stores only the filtered upload. A job has one attempt and never retries a model call. A failed debrief call uses the first three authored debrief seeds; a failed grade call ends the session with `provider`; a budget stop ends it with `budget`. A write needs the session to still be at the stage that the job read, so a deleted session stays deleted. Run `cargo test -p cogore-api --features integration-tests --test auth_http code_practice -- --test-threads=1` for the full HTTP and worker flow with a local model fixture.

The worker stores committed reserve texts and their hash with the validated revision in one transaction. A later translation job reads that exact revision. It records `textSource: committed` and `translationQa: not_run`; local structure and simulation checks do not claim external language QA. Generated translations store source, text, task, and glossary proofs from the shared helper. A hard 402, a budget stop, or a provider delay stops further calls in the batch. Remaining locales use English and enter private review.

Provider `Retry-After` delays are never shortened. Generation saves completed attempts before a transient retry. A retry that would cross its two-hour deadline marks the date failed. The daily requeue keeps a separate counter. This work does not enable a paid schedule.

## Histogram and leaderboard cache jobs

`stats.histograms` runs every ten minutes. It rebuilds bounded aggregate pages from `level_stats`. A lost Redis cache or missing CDN object is rebuilt on retry. The public CDN JSON adds a 19-digit `cacheGeneration`; the API histogram response stays unchanged. Conditional S3 writes and monotonic Redis generations prevent a delayed old request from replacing a newer cache.

`lb.snapshot` runs hourly. It rebuilds at most 32 scopes per job and 1,000 accounts per scope, checks the Redis members and scores against the source, then writes internal Postgres snapshots. Daily keys expire after 30 days. Native verified campaign runs must match the current pack's seed, simulator and content version. Current user privacy is checked and locked through publication. Public reads still use live SQL filters; these internal snapshots are not public account profiles.

The first schedule sets `leaderboard.source_version` once. At a coordinated local deployment, set `CONTENT_PACK_PATH` to the trusted new pack and run `cogore-worker --set-leaderboard-source-version`. The command waits for current snapshot transactions, sets the version, and removes old internal snapshots. Old workers and jobs then fail with `Leaderboard source changed`. The command does not remove source runs or change live services. Migration 021 is still approved only for isolated test databases until a shared deployment handoff.

Cleanup removes audit events at 400 days and clears their IP hashes at 90 days. These cutoffs use the worker UTC clock. Recent event metadata stays intact. The real cleanup job and repeated body both have an integration test.

## Daily reminders

The hourly `email.daily_reminder` scan selects at most 64 accounts per page. It queues the exact local 09:00 within that UTC hour, including fractional time zones. An absent zone uses UTC. The sender rechecks the date and hour after the account lock, then checks opt-in, current verified email, account state, publication, and native verified daily completion. A job dedupe key limits each account to one attempt per local date.

The job records `deliveryStatus: started` before SMTP. On success it records `complete`; an ineligible account records `skipped`. A lost SMTP reply, ten-second timeout, or a later retry after a started attempt returns terminal `Delivery uncertain`. It sends no second copy and never marks that case delivered. A crash can lose a reminder. The shared account lock is held through the attempt, but the job row remains free for lease renewal.

Email copy uses the three fixed `email.daily.*` keys in all 11 shared catalogs. Local tests check plain text/HTML, safe links, no tracking image, fractional zones, DST, late opt-out/completion, two workers, bounded pages, and uncertain delivery. Browser Settings-to-reminder proof remains for the next coordinated backend/app checkpoint.

## Campaign re-verification

At an explicit simulator major upgrade, `--set-leaderboard-source-version` also advances the durable `leaderboard.sim_version` baseline and queues `runs.reverify`. The first setup records a baseline. Normal cron work cannot advance it. Three numeric version fields are required; downgrades and malformed versions fail. Keep this command in the coordinated deployment step with the matching native worker and trusted pack.

The scan selects one best verified passing original composite-score run per account, then the first 1,000 accounts per campaign level. Ties are stable. It records fixed eight-run pages and evaluates each with the new pack's authored seed, level, par and simulation resources. It records pass, fail or invalid input in `run_evaluations`; missing private storage retries. Job lease and deployment checks protect each final insert. Repeated work uses the same key and preserves the first complete result.

Current campaign ranks and solution access use only an exact-version passing source or evaluation. Failed, invalid and stale evaluations cannot grant current access. All source reports, attempts, XP, shares and daily/duel outcomes stay unchanged. Migration022 remains isolated until the next explicit shared database handoff. Tests use real native simulation, Postgres, Redis, local MinIO and HTTP; they do not run another release's engine binary.
