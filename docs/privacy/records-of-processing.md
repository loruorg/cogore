# Records of processing (GDPR Art. 30(1))

- Controller: Internet Technology Services LLC, registered in the United States. US law governs
  the terms. Postal address: `[ADDRESS]`. Contact for all privacy requests: `contact@cogore.com`.
- Representative in the EU (Art. 27): `[name or "not needed"]`. The controller has no EU
  establishment, so Art. 27 applies unless the processing is occasional and low risk. Decision for
  the operator.
- Data protection officer: none. Art. 37 does not apply: no large-scale systematic monitoring and
  no special categories.
- Last review: 2026-12-28. Review each release that adds a field or a processor.

Data subjects: account holders (16 or older), other players who appear in their data (friends,
room members, duel opponents), and site visitors (IP address at the edge, visit statistics).
No special categories (Art. 9) and no criminal data (Art. 10) are processed.

| # | Activity | Purpose | Basis | Data categories | Recipients | Transfers | Retention | Security |
|---|---|---|---|---|---|---|---|---|
| 1 | Accounts and sign-in | make and keep an account, sign in, second factors | 6(1)(b) | email, handle, display name, locale, GitHub id and login, passkey public keys, encrypted TOTP secret, hashed recovery codes, sessions | hosting, email provider, Cloudflare (Turnstile), GitHub (independent) | US vendors: DPF or SCCs | account life; sessions 30/180 days; codes 10 minutes | hashed tokens, HMAC with peppers, AES-256-GCM, step-up |
| 2 | Age rule | accept accounts only from 16 | 6(1)(c) and 6(1)(f) | time of the "16 or older" answer | hosting | none | account life | as 1 |
| 3 | Game sync and features | progress, runs, boards, daily, duels, challenges, rooms, friends, shares | 6(1)(b) | game data, room messages, board titles, share titles | hosting, Cloudflare R2 | as 1 | account life; room messages 365 days | access checks per route |
| 4 | Public features | public profile, ranks, public shares | 6(1)(b), at the player's choice (off by default) | handle, display name, country, scores, marks | the public | none | until turned off | private by default |
| 5 | Security and abuse prevention | rate limits, security log, bot check, second-factor lock | 6(1)(f) | keyed IP hash, security events, device label | hosting, Cloudflare | as 1 | log 400 days; IP hash 90 days; counters 24 h max | no raw IP stored |
| 6 | Moderation | keep shared text safe; reports; feedback | 6(1)(f) | the text under review, reporter and subject ids | staff, OpenRouter (Jev, after the PII filter) | US: DPF or SCCs | resolved reports 400 days; feedback 365 days | local PII filter, zero-retention request |
| 7 | Required emails | codes, links, security and account notices | 6(1)(b) and 6(1)(f) | email address, notice text | email provider | `[tool]` | not stored after sending | no tracking pixels |
| 8 | Optional emails | daily reminder, friend notices, friend digest | 6(1)(a) | email address, handles of friends, scores | email provider | `[tool]` | until withdrawn; notices 90 days | one-click unsubscribe |
| 9 | Operations | logs, metrics, backups | 6(1)(f) | request path and status (no IP); encrypted database copies | hosting, Backblaze B2 (backups) | `[tool]`; B2: DPF or SCCs | logs 14 days; backups 30 days | age encryption, offline key |
| 10 | Rights requests | answer access, export, deletion, correction, objection | 6(1)(c) | request date, type, outcome; mail to `contact@cogore.com` | Zoho (mailbox) | US: DPF or SCCs | 3 years (`dsar-runbook.md`) | operator only |
| 11 | Code practice review (opt-in) | debrief questions and rubric feedback on code that the player uploads | 6(1)(a) | uploaded code and notes, debrief answers, feedback, problem, target level, language; account id or none for a guest | hosting, OpenRouter and its zero-retention model provider (after the PII filter) | US: DPF or SCCs | 30 days after upload; at once on account deletion | consent box before upload, local PII filter, zero-retention request, no email, IP or account id in prompts |
| 12 | Visit statistics | see which pages people use and improve them | 6(1)(f) | page, referrer, language, time zone, screen size, time and scroll depth, browser, system, device type, country, region, city, network, daily visitor code | hosting; Micaforge is our own service | none outside the EEA except Cloudflare (as 1) | daily key 48 hours; then statistics with no link to a person, no limit | no cookie, no stored IP address, off with Global Privacy Control or Do Not Track (`analytics.md`) |
| 13 | Study data sync | keep lessons, answers, review schedules, settings, own cards and notes the same on each device of the account | 6(1)(b) | lesson status, answers, schedules, settings, rounds, text of own cards and notes, times | hosting | as 1 | account life; at once when the player deletes the study data or the account; keys of deleted items 90 days | session and CSRF check, owner-only route, no log, no model call, no moderation |

Technical and organizational measures (Art. 32): TLS everywhere; HSTS; strict CSP; session tokens
and IPs stored only as keyed hashes; second factors and step-up for sensitive actions; encrypted
TOTP secrets; key rotation runbook; database and Redis only on the internal network; encrypted
backups with an offline key; least-privilege database roles; deletion and retention jobs with
integration tests.
