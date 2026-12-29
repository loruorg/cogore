# API contracts

`contract-routes.json` lists each operation, request, response, access rule, query parameter, and implementation state. `routes.rs` and the OpenAPI export have the same operations. Unfinished handlers return 501. Readiness checks Postgres and Redis. It returns 503 if either service is unavailable.

Generate the contract with `cargo run -p cogore-api --bin export-openapi`. Generate the client with `pnpm --filter @cogore/api-client generate`. The export joins utoipa route schemas with schemars output from the pure content and simulator crates. It does not make the simulator depend on HTTP libraries.

Contract decisions:

- Use decimal strings for full-width simulation seeds.
- Use RFC 9457 problem JSON with stable `code` and `requestId` fields.
- Add `GET /v1/me/passkeys` and `GET /v1/me/security-events` for Settings.
- Add `POST /v1/client-errors` from the operations plan.
- Keep standard Yjs message types 0 and 1. Type 4 carries a moderated room event as UTF-8 JSON after the message type varuint.
- A client may view ranks without an account. It needs a verified account run to enter ranks.
- The route manifest states the authorization rule. The HTTP integration suite checks each implemented account flow against real storage.

## Integration and E2E coverage

The final test suite must cover every route in the manifest and every user function. A 501 assertion is a Phase 0 test only. It is not evidence that a feature works.

Use local Postgres, Redis with AOF, MinIO, an SMTP test inbox, and an OAuth test provider. The OAuth test provider must support state, PKCE, token exchange, verified email responses, and changed login names. Use test email delivery to read the real code sent by the service. Do not add production endpoints that expose codes or tokens.

Run the real API and worker. Use separate browser contexts for users, sessions, roles, and documents. Set a test clock through the service dependency interface, not through a public route. Control provider and clock dependencies only in the test process or explicit local test configuration.

Each implemented operation needs success, input validation, authorization, persistence, and relevant failure checks. Include cross-user access, duplicate requests, simultaneous writes, rate limits, expiry, and replay. Assert database and object-store results where an HTTP response is not sufficient.

The worker suite must execute actual queued jobs and verify each status change. The sync suite must kill and restart the server, then verify that acknowledged updates remain. Daily tests must run real simulator validation before publication. Test provider failures and reserve fallback. LLM provider fixtures may control provider output; they must not replace simulator checks or job execution.

Keep a coverage map from the route manifest and user functions to test cases. CI must fail when an implemented route or user function lacks required E2E coverage. Credentials and local service logs stay on the local test host.

## Local server and checks

Set DATABASE_URL, REDIS_URL, SESSION_PEPPER, EMAIL_CODE_PEPPER, TOTP_ENC_KEY, TURNSTILE_SECRET, and SMTP settings. The two peppers must each have at least 32 bytes. TOTP_ENC_KEY must encode 32 bytes with URL-safe base64 without padding. Production rejects the development fixture peppers and all-zero encryption key.

Set CONTENT_PACK_PATH to a built core JSON file or to its manifest.json. The loader checks the manifest hash and simulator version. Server targets, fixed seeds, and par values come from this pack. The API rejects an extra client par field.

Run `cargo run -p cogore-api -- migrate` to apply the SQL migrations. Server startup also applies them. Run `cargo run -p cogore-api` to start the server. Health is `/healthz`; readiness is `/readyz`.

Build the test pack with `cargo run -p cogore-cli -- content build signal-01 --partial --output apps/web/public/packs`. Run `cargo test -p cogore-api --features integration-tests --test auth_http -- --test-threads=1`. The tests need TEST_DATABASE_URL and TEST_REDIS_URL. The database user needs CREATE DATABASE permission. Local defaults use Postgres port 55432 and Redis port 56379. TEST_CONTENT_MANIFEST can select another test manifest. Tests create and delete their own databases and use unique Redis key prefixes.

The suite starts live SMTP and HTTP provider fixtures. It checks code delivery, expiry, concurrent proof use, sessions, TOTP, recovery codes, email changes, GitHub PKCE, the 72-hour recovery wait, native run verification, guest progress, XP, histograms, top designs, and one daily rank per account. Browser coverage is a separate required gate.

Production email provider adapters and the other worker jobs remain in progress. Progression reads use verified results. Large run boards use private compressed object storage. Daily and duel publication checks need the worker and sync service. Deletion uses a durable job. The worker calls `cogore_db::delete_account_if_due` and dispatches its storage deletion jobs.


Passkey browser checks use a real Chromium resident authenticator. Start the local API and site with `localhost`, not an IP address. Set WEBAUTHN_RP_ID=localhost and use that same hostname for the site and API. Run `node crates/api/tests/passkey_browser.mjs`. TEST_SITE_URL and TEST_API_URL can select other local ports. The test requires the explicit local Turnstile provider fixture. It never intercepts API requests. Standard browser credential JSON is the finish body; use the browser parseCreationOptionsFromJSON, parseRequestOptionsFromJSON, and toJSON methods.

Private export checks require a real S3-compatible local service and the cogore-private bucket. Set TEST_S3_ENDPOINT, TEST_S3_ACCESS_KEY_ID, and TEST_S3_SECRET_ACCESS_KEY. Run `cargo test -p cogore-api --features storage-integration-tests --test auth_http account_export -- --test-threads=1`. The test downloads the signed JSON file, rejects unsigned access, checks user scope and secret fields, checks the daily limit, and deletes its own objects. Export URLs expire after 24 hours. Durable jobs perform object cleanup. The worker integration suite checks the full cleanup lifecycle.

For this local work session, use `cargo +stable` and CARGO_BUILD_JOBS=4 for all Rust checks. CI uses the pinned toolchain.

Coach, moderation, and daily administration now use real handlers. Coach calls contain server content IDs, catalog types, counts, metrics, and numeric values. They contain no account identity, board labels, or bot-check token. The leak gate uses authored explanation text. A missing model, unavailable budget, invalid model result, or leak score of 0.5 and above uses authored hints.

Profile handles use local syntax, reserved-name, and review checks. Changed display names enter private review unless they equal a locally accepted handle. No profile name or handle goes to a provider. Admin review requires a fresh step-up and records an audit entry. Report details are private. Mute lasts 24 hours; Ban lasts 30 days and revokes sessions. Shared-level creation and its automated text gate remain open work.

Feedback is stored before a `feedback.triage` job is queued. The worker sends only the bounded feedback text to Jev. It holds text that contains a stored profile identity, an email marker, a long digit sequence, or a UUID for local review. It never sends feedback context. A missing provider or missing confidence also selects review.

Daily admin reads and writes require fresh step-up. Manual input receives native reference, naive, blank-board, mutation, margin, text, and checkpoint checks. Rendering and publication use the worker and object store. Manual locale text is treated as admin-reviewed text after length and placeholder checks. The public API never exposes reference boards.

The API links the worker library to reuse daily validation. The seven HTTP tests in `tests/support/coach_admin.rs` use actual Postgres, Redis, SMTP, local provider servers, and S3. Run them with the `storage-integration-tests` feature and the same `TEST_S3_*` settings as the other storage tests. They do not replace browser coverage or full task calibration.

Account exports include the account's own held profile text. They exclude private report review details and the admin identity. Account deletion removes owned feedback and review snapshots for the account and its rooms, messages, and shared levels.

Room creation, membership, invites, role changes, closure, and chat now use the database and real sync actors. Invite codes are hashed, scoped to a room, and expire after seven days. A row lock keeps concurrent joins within the member limit. Invite use does not change an existing role. Closed rooms reject sync and invite use. The chat limit is10 messages per 10 seconds per user. Hidden text is available only to its sender and admins. Admin hide sends an empty hidden chat event to remove displayed text. Admin allow publishes held text only after its transaction commits.

The room control state retains a server-selected input and native final report. These shared room runs do not write XP or ranked progress. Each player must use the normal verified run submission for personal progress. HTTP/WebSocket tests cover the controls, reconnect, driver loss, role changes, concurrent membership, invite expiry, private review, provider privacy, mute, and limits. Full room UI E2E and deployment load remain required.

Live duel queues, private build windows, timed SQL update proof, authoritative burn-in, Glicko-2, ghost offers, and private result replays now have real handlers. The server selects the level and keeps the burn-in seed private until the result. Old content versions cannot supply a ghost to a new pack. Ghost evaluation retains the recorded edit count. Review holds rating and XP until an admin decision. The checked local pool has four levels; the release gate still requires 60.

Run `node crates/api/tests/duel_browser.mjs` for four browser transport profiles with two real accounts, Yjs edits, private board checks, API restart, native worker judgment, and result replay. The script creates its own database. Optional TEST_API_BINARY and TEST_WORKER_BINARY select a matching build pair under the workspace .local directory. The current implementation has migration 012; the saved room checkpoint has 011. Do not mix these checkpoints in one database.

The document provider now has `flush(): Promise<void>`. It sends a request on the ordered sync socket and resolves only after prior edits are stored and applied. Causal gaps, access loss, connection loss, and a 10-second timeout reject the wait. After reconnect, call flush again. The HTTP test checks causal gaps and access loss. The browser suite checks all four profiles and uses an isolated database lock to prove the real timeout. Chaos now has server-timed phases, frozen board swaps, private single-use cards, native SLO scoring, and replay events. The real HTTP test compares the full stored report and SLO time with a separate native replay. The browser script runs live and Chaos flows in all four profiles. Migration 013 stores Chaos state; the root saved-board checkpoint remains on 012. Full duel UI, the 60-level pool, and deployment load checks remain open.

Notice consent uses `GET /v1/me/notice-settings` and the explicit
`POST /v1/me/notices/{purpose}/enable` action. Both require the current session;
the POST also requires CSRF protection. Generation values are exact decimal
strings through the signed 64-bit maximum. A stale generation returns 409.
A generic preference PATCH can disable a notice but cannot enable it.

`GET` and `HEAD /v1/unsubscribe/{token}` serve a static confirmation form.
These reads do not use account data or change consent. The page uses bounded
Accept-Language selection from all 11 catalogs, canonical language tags,
`Vary: Accept-Language`, and `no-store`. It has no script or remote assets.
`POST /v1/unsubscribe/{token}` requires no session, Origin, or CSRF header.
It accepts an empty body or exactly `List-Unsubscribe=One-Click`, up to 64 bytes.
Valid expired, used, stale-generation, and deleted-account links return the
same 204 response. Token syntax or signature errors return a generic 400.
Request logs use the matched route, not the token URL.

API and worker services require the same separate notice key ring. See the
Compose notice settings for rotation and verifier retention. Each issued link
has a 90-day life. At 256 retained links per account and purpose, the worker
defers the next notice; it does not remove a valid link. Migration 029 is the
additive notice store. Local tests apply it only to their isolated databases.
