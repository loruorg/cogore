# Data subject request runbook (GDPR and CCPA/CPRA)

## Deadlines

| Law | Confirm | Answer | Extension |
|---|---|---|---|
| GDPR (Art. 12(3)) | no fixed rule; confirm at once | 1 month from receipt | 2 more months for complex or many requests. Tell the person, with the reason, inside the first month. |
| CCPA/CPRA | within 10 business days | 45 calendar days | 45 more days once. Tell the person inside the first 45 days. |

Use the shorter deadline when the law is not clear. The service is free. Refuse only clearly
unfounded or excessive requests, and give the reason and the right to complain.

## Channels

1. Self-service in Settings (preferred): export, delete, correct email, handle and display name,
   visibility switches, email choices.
2. Email to `contact@cogore.com` (Zoho alias). Reply from the same alias.
3. Authorized agent (CCPA): needs the person's signed permission. Verify the person directly as
   below.

## Verification

- Signed-in requests: the session plus step-up (TOTP, passkey, or a fresh email code) is the
  verification. Export and deletion routes already require step-up.
- Email requests: send a one-time code to the account email from the operator tools, or ask the
  person to use Settings. Never ask for an ID document. Never ask for data that the account does
  not have.
- A request from an address that is not the account email: answer that you cannot find the
  account, and offer the Settings path. Do not confirm that an account exists.
- Passkey-only accounts have no email: the person signs in with the passkey and uses Settings.

## Request types and actions

| Right | GDPR | CCPA | Action |
|---|---|---|---|
| Access, portability | Art. 15, 20 | right to know | `GET /v1/me/export` (Settings > Privacy > Export). JSON, every personal field from `crates/api/src/handlers/privacy.rs`, objects included (board documents inline, share image links). For staff data excluded from the export (`feedback.triage`, `moderation_flags.scores/details/resolved_by`), the operator adds it by hand if the person asks for it. |
| Erasure | Art. 17 | right to delete | Settings > Privacy > Delete. Email request: after verification, ask the person to use Settings. If they cannot sign in, the operator schedules the deletion with the same two writes as `AuthService::schedule_deletion` (set `users.deleted_at`, queue `account.delete` with dedupe key `account.delete:<id>`). There is no admin route for this yet. Deletion completes after 7 days. Tell the person about the 30-day backup window. |
| Rectification | Art. 16 | right to correct | Settings > Account: email (code to the new address), handle, display name. Country and visibility in Settings. Other fields: operator edit after verification. |
| Restriction | Art. 18 | n/a | Turn off public profile and ranks, mute optional emails; for a dispute, the operator sets `banned_until` to stop processing that is not storage, and notes it in the log. |
| Objection | Art. 21 | n/a | Moderation and security processing: explain the legitimate interest, or stop it for that person when the interest does not override. |
| Withdraw consent | Art. 7(3) | n/a | Optional emails: Settings > Notifications, or the one-click unsubscribe link. |
| Opt out of sale or sharing | n/a | yes | Nothing to opt out of: no sale and no sharing. GPC is honored and shown in Settings. |
| Limit sensitive PI | n/a | yes | Not needed: sign-in data is used only to sign in. |
| Human review of an automated decision | Art. 22 | n/a | A moderator reviews the hidden text or the refused handle and answers. |

## Log

Keep one row per request in the operator's private request log (not in the repository): date
received, channel, type, verified (yes or no), date answered, outcome, extension (yes or no).
Store no copy of the exported data. Keep the log for 3 years, then delete it.

## Children

If a report says that an account belongs to a person under 16: verify with the account email,
then delete the account at once (no 7-day grace is needed; the operator runs the deletion and
completes it with the worker). Tell the reporter only that the report was handled.
