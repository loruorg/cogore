# Data inventory

This file lists every place where Cogore keeps personal data. Keep it true to the code.

- The column rules are in `crates/api/src/handlers/privacy.rs` (`TABLES`). Each column of each
  table is `export` (the account export copies it), `secret` (sign-in secrets and keyed hashes,
  never exported) or `internal` (server state with no meaning for the person).
- The test `every_database_column_has_one_privacy_decision` in `crates/api/tests/privacy_http.rs`
  reads `information_schema` after all migrations. It fails when a column has no rule.
- A new personal field or a new processor needs: a rule in `privacy.rs`, a row here and a retention
  rule in `retention.md`. Check that the privacy page (`/privacy`) is still true. It names kinds of
  data and of companies, no periods of single tables and no vendors.

Legend:
- Basis: **C** contract, GDPR Art. 6(1)(b). **LI** legitimate interest, 6(1)(f). **Co** consent,
  6(1)(a). **LO** legal obligation, 6(1)(c).
- Visibility: **owner** (only the person), **friends**, **room** (members of the room),
  **public** (anyone), **staff** (moderators and operators).
- Processors: **HOST** server hosting (`[HOSTING PROVIDER]`), **CF** Cloudflare, **MAIL** email
  delivery (Cloudflare Email Service through the Worker `cogore-email`; no other email vendor),
  **BOX** the `cogore.com` mailbox (Zoho Mail, US data center; receives `contact@cogore.com`),
  **OR** OpenRouter (Jev moderation; code practice review after consent), **BAK** backups (Backblaze B2, bucket `cogore-backups`). All
  Postgres and Redis data goes to HOST and BAK.
- On delete: what account deletion does. **cascade** (row removed with the `users` row),
  **null** (row kept, link to the person removed), **explicit** (removed by
  `cogore_db::delete_account_if_due` before the `users` row goes).

Guests can use the Telegram bot (1.4) and upload a code practice session with consent
(1.7). A guest's browser data is in section 6. Guest practice runs are checked
by the server and not stored.

## 1. Postgres

### 1.1 Identity and sign-in

| Table.columns | Purpose | Basis | Visibility | Retention | On delete |
|---|---|---|---|---|---|
| `users.id` | account key | C | owner, staff (public URLs use the handle) | account life | deleted |
| `users.handle` | name in game, profile URL, friends | C | public when the profile, ranks or a share is public; else friends and room | account life | deleted |
| `users.display_name` | optional name | C | as handle | account life | deleted |
| `users.email`, `users.email_verified_at` | sign-in, notices | C | owner, staff | account life | deleted |
| `users.locale`, `users.prefs` | language, settings (theme, motion, email choices, duel matchmaking) | C | owner | account life | deleted |
| `users.country` | optional flag on ranks and profile; the player sets it | C (player choice) | public on ranks when shown | account life | deleted |
| `users.avatar_url` | reserved; no code writes it | none | none | none | deleted |
| `users.public_profile`, `users.show_on_leaderboards` | visibility choices; new accounts start `false` | C | owner | account life | deleted |
| `users.role`, `users.rev`, `users.xp`, `users.created_at` | role, sync revision, progress | C | owner; xp on public profile | account life | deleted |
| `users.deleted_at` | deletion request time (7-day grace) | C | owner | until deletion | deleted |
| `users.banned_until`, `users.muted_until` | moderation | LI | owner, staff | account life | deleted |
| `age_confirmations.confirmed_at` | the time of "I am 16 or older" for accounts made from 2026-10; no birth date | LO | owner | account life | cascade |
| `identities.*` (provider, provider_user_id, provider_login, email, email_verified) | sign-in methods; GitHub id, login and primary verified email | C | owner | account life | cascade |
| `sessions.*` except `token_hash`; `token_hash` secret | signed-in devices: device label, last seen, step-up state. `country`, `ip_prefix`, `user_agent_short` exist but no code fills them | C, LI | owner | 30 days idle, 180 days max | cascade |
| `passkeys.name`, `created_at`, `last_used_at`; `credential_id`, `passkey_json` secret | passkey sign-in (public key only) | C | owner | until removed | cascade |
| `totp_secrets.confirmed_at`; `secret_enc` secret (AES-256-GCM) | authenticator app | C | owner | until turned off | cascade |
| `recovery_codes.used_at`; `code_hash`, `lookup_mac` secret | recovery codes | C | owner | until regenerated | cascade |
| `account_recovery.*`; token hashes secret | 72-hour recovery | C, LI | owner | 10 days max | cascade |
| `auth_flows.*` (all internal or secret) | GitHub sign-in step (PKCE verifier, return path, age answer); GitHub id and login while a connection waits for its email code | C | none | 10 minutes | cascade |
| `email_codes.*` (all internal or secret): `email_hash`, `email_cipher` (encrypted address), `code_hmac`, `magic_token_hmac`, `ip_hash` | sign-in codes and links | C, LI | none | 10 minutes | explicit |
| `pending_mfa.*` (internal or secret): `token_hash`, `ip_hash`, device label | second sign-in step | C | none | 5 minutes | cascade |
| `audit_log.kind`, `meta`, `created_at`; `ip_hash` secret | security log shown in Settings | LI | owner | 400 days; `ip_hash` cleared at 90 days | cascade |
| `account_exports.*`; `object_key` internal | export files | C | owner | 24 hours | cascade + object job |
| `unsubscribe_tokens.*`; `nonce_hash` secret | one-click unsubscribe | Co | owner | 90 days + 30 days | cascade |
| `push_subscriptions.endpoint`; `keys` secret | web push (no route yet; empty) | Co | owner | until expiry | cascade |

IP addresses: the API never stores a raw IP. `ip_hash` is HMAC-SHA256 of the IP with the session
pepper. Request logs have no IP (section 4).

### 1.2 Play, progress and results

| Table | Personal columns | Purpose | Basis | Visibility | Retention | On delete |
|---|---|---|---|---|---|---|
| `progress` | all | synced progress | C | owner | account life | cascade |
| `verified_level_bests` | all | server-checked bests | C | public on ranks if shown | account life | cascade |
| `runs` | all but `board_key` | runs, reports, board, edit log, answers (structured, no free text) | C | owner; top designs to players who passed (no name) | account life | **null**: kept without the account id for histogram integrity |
| `run_evaluations`, `run_path_inputs` | all | re-checks of a run | C | owner | as the run | as the run |
| `run_idempotency` | all but `body_hash` | upload receipts | C | owner | 90 days | cascade |
| `daily_results`, `daily_streaks`, `daily_mark_candidates` | all | daily board; `daily_streaks.last_gap_freezes` gives the "A freeze kept your streak." line | C | public on the daily board if shown | account life | cascade |
| `concept_memory` | all | spaced review per concept (stability, last pass, review counts) | C | owner; the public profile shows mastery states only | account life | cascade |
| `season_standings` | all | season score from Daily percentiles, rank, final standing | C | public profile line if the profile is public | account life | cascade |
| `weekly_goals` | all | weekly goal (3 or 5 active days; no row is off) | C | owner | account life | cascade |
| `rivals` | all; `rival_id` is a friend's id | up to 3 rivals chosen from friends | C | owner | account life | cascade (both ids) |
| `study_items` | all but `value_bytes`, `value_hash`, `rev` | study data on each device of the account: lesson status, answers, review schedules, settings, rounds, one row of counts for each study day (points, streak, quests; no text), and the cards and notes that the player writes. Player text is never logged, never sent to a model or to moderation, never shown to others | C | owner | account life; a deleted item keeps its key with no value for 90 days | cascade |
| `study_state` (internal) | sync position, item count, total size (at most 20 MB), time of the last "delete all study data" | keeps devices in step after a deletion | C | none | account life; the deletion time 90 days | cascade |
| `user_marks` | all | earned marks | C | public profile if on | account life | cascade |
| `ratings`, `league_members` | all | duel rating, leagues | C | public on ranks if shown | account life | cascade |
| `leaderboard_snapshot_entries` | all | rank snapshots | C | public if shown | replaced at each snapshot | cascade |
| `challenge_attempts`, `challenge_stage_results`, `challenge_final_results` | all | challenges | C | owner | account life | cascade |

### 1.3 Duels

| Table | Personal columns | Notes | On delete |
|---|---|---|---|
| `duels` | match facts; `winner_id` internal (can be the other player) | C, visible to both players | `winner_id` **null** |
| `duel_players`, `duel_updates`, `duel_meters`, `duel_chaos_cards` | the person's rows; `target_user_id` internal | C, both players see the live duel | cascade |
| `duel_queue`, `duel_tickets`, `duel_ghost_offers` | queue state; tickets secret | C, minutes | cascade; also Redis queue |
| `duel_reward_activation`, `duel_reward_events` | rewards; `opponent_id` internal | C | cascade; `opponent_id` **null** |

### 1.4 Social and shared content

| Table | Personal columns | Purpose | Basis | Visibility | Retention | On delete |
|---|---|---|---|---|---|---|
| `boards` | title, level, kind, size, times; `r2_key` internal | cloud boards | C | owner, room members | account life | cascade + object and Redis jobs |
| `rooms` | title, members limit, times; `invite_code` secret | co-op rooms | C | room | 30 days after close | owner: cascade; `driver_id` **null** |
| `room_members` | all | membership | C | room | room life | cascade |
| `room_messages` | text | room chat | C | room, staff, OR (Jev, after the PII filter) | 365 days | cascade |
| `room_invites` | role, times; `token_hash` secret | invites | C | owner | until expiry | cascade |
| `shares` | title, snapshot, report, image key, locale | shares | C | public if public | account life | explicit (+ image object job) |
| `friends`, `friend_requests` | both people's ids | friends | C | the two people | account life | cascade (both directions) |
| `user_levels` | spec, texts, boards; `review_token_hash` secret | levels the player makes | C | owner, staff | account life | cascade |
| `feedback` | text, context; `triage` internal | feedback | LI | staff, OR (Jev, after the PII filter) | 365 days | explicit |
| `moderation_flags` | reporter, subject, reason; `scores`, `details`, `resolved_by` internal (staff data) | reports and reviews | LI | staff, OR | 400 days after the decision | explicit (as reporter and as subject) |
| `retention_notice_state`, `retention_notices` | email choices, notice rows | in-app notices, email consent | Co | owner | notices 90 days | cascade |
| `friend_digest_*`, `notice_*` tables (internal) | ids and copies of run numbers for friend notices | Co | none | until sent; deleted with either person | cascade |
| `discord_links` | account ID, Discord user ID, chosen path, last path role and next try | give points, show the streak and set the path role on the Discord server | Co | owner; the role is public on the Discord server | until disconnected | cascade |
| `discord_flows` | account ID, state hash and PKCE verifier (secrets), expiry | finish one connection | Co | none | 10 minutes or until used | cascade |
| `discord_quizzes`, `discord_quiz_answers` | Discord user IDs of the host and the players, choices | run a group quiz and show its scores in the channel | C | players in the channel; owner when connected | 3 hours | answers explicit in the next worker cycle, all rows after 3 hours |
| `discord_posts`, `discord_known` | text of posts, IDs of pages | send one post a day of each kind | none | none | posts 7 days | no personal data |
| `telegram_chats` | chat ID, optional account ID, subject, UTC hour, last quiz day and last command time | reply to commands and send daily quizzes on request | C for replies, Co for daily quizzes and account links | owner | 10 minutes after a command unless subscribed or linked | cascade |
| `telegram_links` | account ID, token hash (secret), expiry | connect one private chat | Co | none | 10 minutes or until used or replaced | cascade |
| `telegram_polls` | chat, account, poll and question IDs, day, expiry | credit the first answer to a linked quiz in `study_items` | Co | owner | until the first answer or 24 hours | cascade |
| `telegram_queue` | chat ID, action, subject, day and delivery state | send a reply or scheduled quiz | C for replies, Co for reminders | none | replies 5 minutes, reminders to the end of the UTC hour, channel posts to the end of the UTC day | cascade |
| `telegram_updates`, `telegram_rate` | update ID and receipt time, global send time | prevent duplicate updates and limit sends | LI | none | update IDs 48 hours, one global time | no account link |

### 1.5 Tables with no personal data
`daily_levels`, `daily_mark_cohorts`, `duel_reward_policy`, `board_ids`, `room_runs` (game state of
a room), `leagues`, `leaderboard_snapshot_sets`, `level_stats` (counts only), `feature_flags`,
`jobs` (see 1.6), `llm_calls`, `llm_daily_budget`, `llm_purpose_budget` (no user id and no text),
`notice_acceptance_clock`, `unsubscribe_keys`, `friendship_incarnations` (two ids; cascade).

### 1.6 Job queue
`jobs.payload` and `jobs.dedupe_key` can hold an account id (for example `account.delete:<id>`,
email notice jobs). On deletion, `erase_job_records` sets the payload to `{"erased":true}`, gives a
new dedupe key and marks pending jobs done. Object and document deletion jobs keep their keys,
because the keys hold no account id (`exports/<export id>.json`, `docs/<doc id>/...`). Finished
jobs are deleted after 30 days.

### 1.7 Code practice

Opt-in. The player ticks consent before the upload, and the upload carries `consent: true`.
The local PII filter (`crates/llm/src/pii.rs`) runs on the files, the notes and the answers
before storage. The table name below is the planned name; the API workstream keeps it true.

| Table | Personal columns | Purpose | Basis | Visibility | Retention | On delete |
|---|---|---|---|---|---|---|
| `code_sessions` | account id (none for a guest), problem id, target level, language, uploaded files and notes, consent time, debrief questions and answers, feedback, status, times; upload token hash secret | guided practice and its feedback | Co | owner, OR (files, notes and answers, after the PII filter) | 30 days after upload | cascade |

`llm_calls.code_session_id` links a call to its session for the cost of each session. It holds
no text. It becomes NULL when the session is deleted. A guest session has no account, so it is
not in an export; it is deleted after 30 days.

## 2. Object storage (Cloudflare R2)

| Bucket and key | Content | Basis | Visibility | Retention | On delete |
|---|---|---|---|---|---|
| private `docs/<doc id>/<uuid>.bin` | board documents (Yjs snapshots), with notes and labels that the player types | C | owner, room | board life | `storage.delete` job |
| private `exports/<export id>.json` | account export; no account id in the key | C | owner (signed URL, 24 h) | 24 hours | `storage.delete` job |
| private `runs/<yyyy>/<mm>/<run id>.json.zst` | large run boards | C | owner; anonymous top designs | run life | kept with the anonymous run (no account id inside) |
| private `duels/<duel id>/core.json` | duel level core | none | both players | duel life | kept (no personal data) |
| public `og/board/<hash>.png` and other `og/` cards | share images | C | public | share life | `storage.delete` job unless another share uses the same image; `og/level/*` previews are not personal |
| Backblaze B2 bucket `cogore-backups` (not R2) | age-encrypted database dumps, base backups and WAL | LI | operator | 30 days | expires |

## 3. Redis

All keys start with `REDIS_NAMESPACE`.

| Key | Content | Retention | On delete |
|---|---|---|---|
| `<ns>:rl:<bucket>:<subject>` | rate-limit counter. Subject: base64 of the account id, or of the keyed IP hash, or of the email hash | the limit window, 24 h max | account subjects deleted by `privacy.erase_cache` |
| `<ns>:mfa:fail:<user id>` | second-factor failure count | 15 minutes | deleted by `privacy.erase_cache` |
| `<ns>:duel:q:live`, `<ns>:duel:q:chaos` | duel queue (sorted set of account ids) | while queued | member removed by `privacy.erase_cache` |
| `<ns>:lb:*` | leaderboard caches (sorted sets of account ids) | until refresh | member removed by `privacy.erase_cache` |
| `<ns>:ydoc:log:<doc>`, `<ns>:ydoc:owner:<doc>`, `<ns>:ydoc:deleted:<doc>` | board document updates, server affinity, delete marker | doc life; marker 24 h | `sync.delete` job |
| `<ns>:room:notifications:<doc>`, `<ns>:room:notification:<event>` | room events for members | short TTL | expires |
| `<ns>:github:stars`, `<ns>:github:stars:poll` | Public repository star count and ETag. The worker sends no visitor data to GitHub. | Until replaced. The poll key expires after one hour. | No account data to export or delete. |
| `<ns>:hist:*`, `<ns>:daily:today`, `<ns>:llm:budget:*`, `<ns>:hlc` | counts and service state | n/a | no personal data |

The test `account_export_and_deletion_cover_every_store` scans every key name and value for the
account id after deletion.

## 4. Logs

- API and worker: JSON lines to stdout. Request lines hold `request_id`, `method`, `path`, `status`,
  `duration_ms`. No IP, no user id, no body. A path can hold a handle (`/v1/users/<handle>`) or a
  public id. Job lines hold the job id, kind and status. Retention 14 days (platform).
- Error text in `jobs.last_error` is generic and holds no input.
- Cloudflare keeps its own request logs (with IP) under its terms.

## 5. Data that leaves the servers

| Recipient | Data | When |
|---|---|---|
| MAIL Cloudflare (Worker `cogore-email`, Email Service) | email address, sign-in code or link, notice text, handle in friend digests. The Worker keeps only a random message id for 15 minutes (replay guard) and logs no message data. Cloudflare keeps delivery events and a suppression list for bounced or complaining addresses. | each email |
| BOX Zoho Mail | mail that a person sends to `contact@cogore.com` (address, name, text, attachments) and the replies from that address. This mail does not go through the servers. Kept until the operator deletes it (`subprocessors.md`, open item 5). | each mail to or from `contact@cogore.com` |
| MF Micaforge (our own service) | visit statistics: page without ids or query, referrer, language, time zone, screen size, time and scroll depth. It sees the IP address and user agent and stores neither (`analytics.md`). | each page view, unless Global Privacy Control or Do Not Track is on |
| Discord | user ID and path role, command replies. Discord sends the name and picture of the member with each command. Cogore does not keep them. | commands, connections and roles that the person requested |
| Telegram | chat ID, quiz or bot reply, optional single-use connection link. Cogore keeps no chat text, names or profile photos. | bot commands, private connections and daily questions the person requested |
| CF Turnstile | browser signals and IP, `remoteip` from the API | sign-in, step-up, recovery and share sheets only |
| GitHub | the OAuth exchange; Cogore reads id, login, primary verified email. The access token is not kept. | GitHub sign-in only |
| OR Jev | the text under review (handle or display name not sent today; room title, chat message with up to 5 earlier messages, share title, feedback, report reason) after the local PII filter. No account id, email or IP. | moderation |
| OR chat models | no personal data: only game content is sent | daily, hints |
| OR code review chat model | the files, notes and debrief answers of one code practice session, after the local PII filter, with the problem text. No account id, email or IP. Requests ask for providers that keep no data. | only after the player's consent; at most 2 calls for each session |

## 6. Browser storage

| Store | Key or name | Content | Retention |
|---|---|---|---|
| Cookie (API host) | `cg_session` | session token (HttpOnly, Secure, SameSite=Lax) | 180 days max |
| Cookie (API host) | `cg_oauth` (path `/v1/auth/github`) | GitHub sign-in state | 10 minutes |
| localStorage | `cogore:theme`, `cogore:reduced-motion`, `cogore:open-all` | appearance and level list view | until cleared |
| localStorage | `cogore:sound`, `cogore:quiet` | sound on or off, and quiet mode (hides points and streaks) | until cleared |
| localStorage | `cogore:study-device` | random id of this browser, so that two devices do not overwrite one study day. It is the end of the key of a `day` row in `study_items` | until cleared |
| localStorage | `cogore:game-chip`, `cogore:study-home`, `cogore:path`, `cogore:streak-seen` | last known goal, streak, next step and path, so the page shows them before the database opens | until cleared |
| localStorage | `cogore:train:1`, `cogore:train:reward` | best and last five runs of the training game, and the day of its reward | until cleared |
| localStorage | `cogore:signin-completion` | random value that tells other tabs that sign-in finished | until cleared |
| IndexedDB | `cogore-local` | random guest id, settings, progress, queued runs (with account id), histograms, local attempts, upload receipts, saved boards | until cleared |
| IndexedDB | `cogore-study` local rows | imported cards, tags, images and optional review dates stay on this device. Study export includes them. Only Send to Anki sends the selected cards to the local app | until the card, study data or site data is deleted |
| IndexedDB | `cogore-study` | study data (lesson status, answers, review schedules, settings, own cards), with the account id when signed in | until cleared |
| localStorage | `cogore:interview-round:<id>`, `cogore:drill-clock` | an open interview round with notes, estimates, line IDs and elapsed times, and the choice to hide the drill clock | until the round ends, study data is deleted, or cleared |
| sessionStorage | `cogore:<owner>:interview-day` | local date and up to five scores for the combined result | used that day. Cleared on restart, study data deletion or tab close |
| Page memory | microphone recordings | audio after the learner selects Record answer. The browser stops recording when the tab is hidden. Audio never leaves the device or enters account exports | until the learner deletes the take, ends the round or leaves the page. A downloaded copy stays on the device |
| Cache Storage | `cogore-interview-voice` | public interviewer clips for offline playback | until the browser or learner clears the cache |
| IndexedDB | `cogore-challenges` | challenge progress | until cleared |
| IndexedDB | `cogore:board:<id>` | one board document each | until the board is deleted or cleared |
| IndexedDB | `cogore-sim-keyframes-v1` | replay cache | until cleared |
| localStorage | `mf-opt-out` | the visit statistics script reads it; Cogore never writes it | not written |
| Cache Storage | `cogore-public-api`, `cogore-daily-*`, `cogore-opened-pages`, `cogore-images`, `cogore-queue-history-v1` and app caches | public files and API answers | until replaced or cleared |

No analytics, ad or third-party tracking data is written. The Global Privacy Control and Do Not
Track signals are read and never stored; each one turns the visit statistics off.
