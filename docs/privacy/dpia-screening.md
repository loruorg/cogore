# DPIA screening (GDPR Art. 35)

Date: 2026-12-28. Reviewer: privacy workstream. Review again when a feature adds a new data kind,
a new processor, profiling, or data about children.

## Screening against the EDPB criteria (WP248 rev.01)

| Criterion | Present? | Notes |
|---|---|---|
| Evaluation or scoring | Partly | Game scores, ranks and duel ratings score play, not the person. No profiling for ads or decisions about the person. |
| Automated decisions with legal or similar effect | No | Jev moderation can hide a message or share title, and a handle waits for review. No legal or similarly significant effect. A person reviews on request. |
| Systematic monitoring | No | No tracking across sites or days. Cookieless visit statistics with a code that changes daily (`analytics.md`). Security logs. |
| Sensitive data or data of a highly personal nature | No | No special categories. Room chat is private between room members but is normal game chat. |
| Large scale | Not at launch | Review at 100 000 accounts. |
| Matching or combining data sets | No | GitHub sign-in adds id, login and email only. |
| Vulnerable data subjects | Low | Accounts only from 16 (self-declared). Guests give no personal data. |
| Innovative technology | Partly | LLM moderation (Jev) through OpenRouter, with a local PII filter and zero retention. Opt-in code practice review: uploaded code goes to a chat model after consent, the PII filter and a zero-retention request. |
| Prevents use of a service or contract | No | Moderation never blocks play; guests play everything. |

Result: two criteria are partly present (scoring of play, innovative technology). A full DPIA is
not required at launch. This screening is the record. Do a full DPIA before any of: profiling for
recommendations or ads, voice or video chat, processing of minors under 16, sale or sharing of
data, or large scale.

## Risks and measures

| Risk | Measure | Status |
|---|---|---|
| Account takeover | email codes with limits, passkeys, TOTP, step-up for export and deletion, session hashes | done |
| Exposure of player text to an LLM vendor | local PII filter (`crates/llm/src/pii.rs`) on every Jev path, filtered text held for local review, zero-retention request on Jev and chat calls, chat models get no player text | done |
| Public exposure of handles and scores | public profile and ranks off by default for new accounts | done |
| Data kept too long | `privacy.retention` job, fixed periods, tests | done |
| Incomplete deletion | one deletion transaction, Redis and object jobs, integration test that scans every table, key and object | done |
| Children making accounts | "I am 16 or older" at every account creation; deletion on report | done |
| Player code sent to a chat model (code practice) | opt-in consent before each upload; text sources only, 200 KB cap; local PII filter before storage and before each call; zero-retention request; no account id, email or IP in prompts; 30-day deletion; in the export and in account deletion | planned |
| Re-identification from anonymous runs | runs keep no account id; board part ids are limited to `[A-Za-z0-9_-]{1,32}` and can hold a short word typed by the player | accepted residual risk |

## Closed findings (2026-10-12)

1. Jev requests to OpenRouter now send `provider: { data_collection: "deny", zdr: true }`
   (`crates/llm/src/jev.rs`); chat calls send the same (`crates/llm/src/chat.rs`).
2. Room titles and room chat (with up to 5 earlier room messages) run `pii::scrub` and the
   known-account check before Jev (`crates/api/src/handlers/rooms.rs`).
3. Share titles use the same filter (`crates/api/src/handlers/shares/title.rs`).
Text that the filter changes stays local and goes to local review. Tests:
`crates/api/tests/llm_privacy_moderation.rs`, unit tests in `crates/llm/src/jev.rs`.

The worker paths (feedback triage, report triage) run `pii::scrub` and then `text_has_identity`.
Rooms and share titles should use the same helper.
