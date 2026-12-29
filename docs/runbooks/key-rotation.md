# Key rotation

Rotate each key once a year, when a person with access leaves, and
at once when a key leaks. Keys live only in the Dokploy environment, the GitHub
environments and the password manager. Never put a key in the repository, a log or a
ticket.

Make a new 32-byte key (base64url, no padding):

```sh
openssl rand -base64 32 | tr '+/' '-_' | tr -d '='
```

## Application root keys

Keys: `SESSION_PEPPER`, `EMAIL_CODE_PEPPER`, `TOTP_ENC_KEY`, `DOC_TOKEN_KEY`. Each has
`<NAME>_KEY_ID` (1 to 255), `<NAME>_PREVIOUS` and `<NAME>_PREVIOUS_KEY_ID`. MACs and
ciphertexts carry the key id; the previous key is read-only.

1. Set `<NAME>_PREVIOUS` to the current key and `<NAME>_PREVIOUS_KEY_ID` to the current id.
2. Set `<NAME>` to the new key and `<NAME>_KEY_ID` to a new id. Never use an id again.
3. Deploy (staging first when it exists). Sign in, use TOTP, open a shared document.
4. Keep the previous key until no live value needs it:
   - `SESSION_PEPPER`: 180 days (the longest session).
   - `EMAIL_CODE_PEPPER`: 1 day (codes expire in minutes).
   - `DOC_TOKEN_KEY`: the longest document token lifetime.
   - `TOTP_ENC_KEY`: until every TOTP secret has the new key id. Check in staging that a
     TOTP secret with the old id still works before you remove the old key.
5. Remove `<NAME>_PREVIOUS` and `<NAME>_PREVIOUS_KEY_ID`. Deploy.

The API and worker refuse to start with a short key, a key of zeros, or a key with the
word "development". Test the new values in staging first.

## Unsubscribe key ring

`UNSUBSCRIBE_KEYRING` and `UNSUBSCRIBE_CURRENT_KEY_ID` (`infra/compose/README.md`).

1. Add a new entry with a new id and a `verifyUntil` at least 90 days after the last link
   that the old key signs. Deploy with the old current id.
2. Set `UNSUBSCRIBE_CURRENT_KEY_ID` to the new id. Deploy.
3. Remove the old entry after its `verifyUntil`. Never use an id again with other bytes.

## Database passwords

Dokploy stack (`docker-compose.dokploy.yml`): roles `cogore_owner`
(`POSTGRES_OWNER_PASSWORD`), `cogore_app` (`POSTGRES_APP_PASSWORD`), `cogore_backup`
(`POSTGRES_BACKUP_PASSWORD`). The Compose file builds the URLs from these values.

1. Change the value in the Dokploy environment (base64url characters only).
2. Deploy. `db-bootstrap` sets the new password before the other services start. Running
   connections stay valid; new ones use the new password.

The administrator of the Dokploy Postgres service (`POSTGRES_ADMIN_PASSWORD`): change it
in the Dokploy database service, then the same value in the Compose environment.

Image stack (`docker-compose.prod.yml`): roles `cogore_owner` (`DATABASE_MIGRATE_URL`),
`cogore_app` (`DATABASE_URL`), `cogore_backup` (`POSTGRES_BACKUP_PASSWORD`), `postgres`
(`POSTGRES_PASSWORD`).

1. `ALTER ROLE <role> PASSWORD '<new>';` as `postgres` (use `\password <role>` in psql).
2. Change the matching value in Dokploy. URL-encode the password in a URL.
3. Deploy. Running connections stay valid; new ones use the new password.

There, the `POSTGRES_*_PASSWORD` values are read only when the volume is new.

## Service keys

| Key | Where to rotate | Then |
|---|---|---|
| `REDIS_PASSWORD` | Dokploy Redis service and the Compose environment | Change both, restart Redis, deploy. |
| `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY` | Cloudflare R2 API tokens | Make the new token, deploy, delete the old token. |
| `BACKUP_S3_*` | Backblaze B2 application keys | Same order. Check with `cogore-restore list` (`docs/runbooks/backup-restore.md`). |
| `EMAIL_WORKER_SECRET` | Worker `cogore-email` and Dokploy | Follow "Secret rotation" in `docs/deploy.md` (the Worker accepts the old and the new secret). Send a sign-in code to test. |
| `TURNSTILE_SECRET` | Cloudflare Turnstile | Rotate in the dashboard (it has a grace period), deploy. |
| `GITHUB_CLIENT_SECRET` | GitHub OAuth app | Make a second secret, deploy, delete the old one. |
| `OPENROUTER_API_KEY`, `JEV_API_KEY` | provider dashboard | Make the new key, deploy, delete the old one. |
| `CLOUDFLARE_API_TOKEN` | Cloudflare, the GitHub environment `deploy` | Roll the token, put the new value into the environment, run `deploy.yml` by hand. |
| `DOKPLOY_DEPLOY_HOOK` | Dokploy (Compose service `cogore`, Deployments, refresh the webhook URL), the GitHub environment `deploy` | Put the new URL into the environment. |
| `DOKPLOY_API_KEY` | Dokploy, GitHub environments (image stack only) | Make the new key, update `staging` and `production`, delete the old key. |

## Backup keys

The age private key opens every backup for 30 days.

1. Make a new key pair (`docs/runbooks/backup-restore.md`, "Keys").
2. Put the new public key into `BACKUP_AGE_RECIPIENTS` next to the old one, deploy.
3. Keep the old private key 30 days (old objects use it). Then destroy it.

If the private key leaked: do steps 1 and 2 with only the new public key, delete the
objects that the old key can open (or let them expire in 30 days and treat them as
exposed), and follow `docs/privacy/breach-runbook.md`.

## A leaked key

1. Rotate the key at once. Do not wait for the previous-key period: a leaked
   `SESSION_PEPPER` or `DOC_TOKEN_KEY` means that all sessions or tokens are unsafe, so
   remove the previous key in the same deploy. All players sign in again.
2. For `TOTP_ENC_KEY`: rotate, then ask affected players to set up TOTP again.
3. Check the logs for use of the key since the leak.
4. Follow `docs/privacy/breach-runbook.md` when personal data can be exposed.
5. Write the incident record (`docs/runbooks/incident.md`).
