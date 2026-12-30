# Retention

Each personal data kind has one fixed period. A job enforces it. Change a period in the code and
in this file in the same change. The privacy page (`/privacy`) promises 90 days after an account is
deleted, except for records for security, legal claims or the law.

Jobs:
- `privacy.retention` (`crates/worker/src/jobs/privacy_retention.rs`): queued once per hour by the
  cron leader (dedupe key `privacy.retention:<hour>`). Each rule deletes at most 1000 rows per
  statement. A full page makes the job run again at once (`JobError::Continue`).
- `cleanup` (`crates/worker/src/lib.rs`): daily. Completes due account deletions, removes closed
  rooms after 30 days and queues expired export files for deletion.
- `privacy.erase_cache`: after each account deletion. Removes the account from Redis.
- `storage.delete`, `sync.delete`: remove objects and document logs.

| Data | Period | Rule |
|---|---|---|
| Discord connections | until disconnected | Disconnect on the site or in `/streak`, or account deletion, removes the row. A role that the person has on the server stays until the person removes it there. |
| Discord connection steps and group quizzes | 10 minutes, 3 hours | The Discord worker deletes expired rows in each cycle. |
| Telegram command chats and pending links | 10 minutes | The Telegram worker deletes expired links and inactive chats without a subscription or account link. |
| Telegram subscriptions and account links | until stopped or disconnected | `/stop` clears the schedule. `/unlink`, Disconnect, a block or account deletion removes both. |
| Telegram polls and updates | polls until answered or 24 hours, update IDs 48 hours | The worker deletes expired rows. Study counts follow the study data rule. |
| Telegram queue | replies 5 minutes, reminders until the end of the UTC hour, channel posts until midnight UTC | The worker skips and deletes expired jobs. |
| Sign-in codes, sign-in links and codes that connect GitHub (`email_codes`) | 10 minutes | `privacy.retention`: delete at `expires_at` |
| Pending second-factor sign-ins (`pending_mfa`) | 5 minutes | delete at `expires_at` |
| GitHub sign-in step (`auth_flows`, cookie `cg_oauth`) | 10 minutes | delete at `expires_at`; cookie Max-Age 600 |
| Sessions (`sessions`, cookie `cg_session`) | 30 days idle, 180 days max | delete at `idle_expires_at` or `expires_at`; sign-out deletes at once |
| Account recovery (`account_recovery`) | 72 hours wait + 7 days | delete at `expires_at` |
| Duel tickets, ghost duel offers | until expiry (minutes) | delete at `expires_at` |
| Room invites | until expiry | delete at `expires_at` |
| Web push subscriptions | until expiry | delete at `expires_at` (no route writes them yet) |
| Unsubscribe links | 90 days valid, then 30 days | delete 30 days after `expires_at` |
| IP hash in the security log | 90 days | set `audit_log.ip_hash` to NULL |
| Security log (`audit_log`) | 400 days | delete |
| Run upload receipts (`run_idempotency`) | 90 days | delete |
| Feedback | 365 days | delete |
| Code practice sessions (`code_sessions`: uploaded files, notes, debrief answers, feedback) | 30 days after upload | `privacy.retention`: delete; a session with no upload is deleted at `expiresAt` |
| Study data (`study_items`: lessons, answers, schedules, settings, rounds, own cards and notes; at most 50,000 items and 20 MB) | account life | `DELETE /v1/me/study` deletes all of it at once |
| Deleted study items (kind and key, no value) | 90 days after the server gets the deletion | `privacy.retention`: delete. Other devices need them to delete their copy. A device that was away for more than 89 days gets the full data again |
| Time of the last "delete all study data" (`study_state.wiped_at`) | 90 days | `privacy.retention`: set to NULL |
| Reports and moderation reviews | 400 days after the decision | delete resolved rows; open rows stay until a decision |
| Room messages | 365 days | delete |
| Closed rooms (with members, messages, runs) | 30 days after close | `cleanup` |
| In-app notices | 90 days | the notice code prunes on write; `privacy.retention` prunes accounts with no new notice |
| Finished and failed jobs | 30 days | delete |
| Account export file and link | 24 hours | `storage.delete` job at `expires_at`; `cleanup` queues any missed file |
| Rate-limit counters (Redis) | the limit window, 24 hours max | Redis `EX` |
| Second-factor lock (Redis) | 15 minutes | Redis `EX` |
| Account data | until deletion | see "Deletion" |
| Runs and scores of a deleted account | kept without the account id | `runs.user_id` set to NULL |
| Daily key of the visit statistics (Micaforge) | 48 hours | Redis `EX`. The visitor codes made with it then cannot be linked to an address (`analytics.md`). |
| Server logs | 14 days | platform log rotation |
| Backups (WAL, base backups, nightly dumps) | 30 days | `BACKUP_RETENTION_DAYS=30` in `infra/postgres/bin/cogore-backup-lib` |
| Client error reports | not collected | `POST /v1/client-errors` returns 501. If it is added: no personal data, 30 days. |
| Unverified sign-ups | not kept | no account exists before a code, link, GitHub callback or passkey succeeds; codes expire in 10 minutes |

## Deletion

1. The person asks in Settings > Privacy. Step-up is needed. `users.deleted_at` is set, an
   `account.delete` job is queued for 7 days later, and an email goes to the account address.
2. During the 7 days, a sign-in that completes every required factor cancels the deletion.
3. After 7 days, `cogore_db::delete_account_if_due` runs in one transaction:
   - queues `storage.delete` for board documents, export files and share images that no other
     share uses, and `sync.delete` for each board document log;
   - deletes shares, share title reviews, email codes, reports by and about the person (profile,
     rooms, messages, levels), and feedback;
   - removes the account from friend notice state;
   - erases job payloads and dedupe keys that hold the account id, and queues
     `privacy.erase_cache`;
   - deletes the `users` row. Foreign keys cascade to every other personal table (see
     `data-inventory.md`). `runs.user_id`, `duels.winner_id`, `rooms.driver_id`,
     `duel_reward_events.opponent_id` become NULL.
4. `privacy.erase_cache` runs 5 minutes later (after every request that read the account has
   ended). It deletes the account's rate-limit keys and second-factor lock, and removes the
   account from the duel queues and leaderboard caches. Then it clears its own payload.
5. A daily mark finalization can defer a deletion for the open UTC day (`marks::defer_daily_delete`),
   so the cohort stays correct. The deletion then runs on the next `cleanup`.

The test `account_export_and_deletion_cover_every_store` proves that after deletion no table row,
Redis key or object holds the account id, email or handle.

## Backup window

Deleted data stays in encrypted backups for up to 30 days after the deletion, then the backup
expires. Backups are encrypted with age; the private key is offline. Nobody reads a backup except
for a restore.

After a restore:
1. Restore to the latest point (WAL, RPO 5 minutes). Deletions and deletion requests up to that
   point are in the restored data.
2. Start the worker. `cleanup` completes every due deletion again, because `deleted_at` is in the
   restored rows.
3. If the restore point is older than the latest deletions (for example a restore from a nightly
   dump), the operator re-applies the deletion requests received after that point from the support
   mailbox and the DSAR log (`dsar-runbook.md`) before the service opens.

## Periods that need operator confirmation

The periods for feedback (365 days), room messages (365 days), resolved reports (400 days),
run upload receipts (90 days), finished jobs (30 days) and backups (30 days) are proposals in
this release. Fixed periods: audit log 400 days, IP hash 90 days, sessions 30/180 days,
codes 10 minutes, deletion grace 7 days, logs 14 days.
