# Backup and restore

Targets: RPO 5 minutes, RTO 2 hours. Retention: 30 days for every backup
object, with no exception (`docs/privacy/retention.md`).

Production runs on Dokploy (`infra/compose/docker-compose.dokploy.yml`). The Dokploy
Postgres service (official `postgres:18` image) archives WAL with its command arguments
into the shared volume `cogore-wal-spool` (`docs/deploy.md`, "Database services").

## What runs

| Part | Where | When | Object |
|---|---|---|---|
| WAL archive | the Dokploy Postgres copies each finished WAL file to `cogore-wal-spool` (`archive_command`); `backup` uploads it | at least every 4 min (`archive_timeout=240`); upload every 1 min | `wal/<file>.zst.age` |
| Base backup | `backup` (`cogore-base-backup`, `pg_basebackup` over the replication protocol) | every 7 days and at the first start | `base/<UTC time>.tar.zst.age` |
| Logical dump | `backup` (`cogore-dump`, `pg_dump -Fc`) | every day after 02:00 UTC | `dump/<UTC time>.dump.zst.age` |
| Pre-deploy dump | `predeploy-backup` (`cogore-dump predeploy`) | before each migration, so on each deploy | `dump/<UTC time>-predeploy.dump.zst.age` |
| Expiry | `backup` (`cogore-backup-prune`) | after each nightly dump | deletes objects older than 30 days |

The image stack (`docker-compose.prod.yml`) runs the same parts with the Postgres image of
`infra/postgres` (`cogore-wal-spool` script as `archive_command`). `BACKUP_WAL=off` turns
off the WAL upload and the base backups (dumps only).

All objects are in the bucket `BACKUP_BUCKET` (`cogore-backups`, Backblaze B2, S3 API)
under the prefix `BACKUP_PREFIX` (`prod` or `staging`). Each object is compressed with
zstd and encrypted with age before it leaves the host. An upload goes to `partial/` first
and gets its final name only when the whole pipe succeeded. The bucket must keep only the
last version of each object (B2 lifecycle rule), so a deleted object does not stay past
30 days.

Postgres roles (`infra/postgres/bin/cogore-db-bootstrap`): the Dokploy administrator
(operator and `db-bootstrap` only), `cogore_owner` (migrations), `cogore_app` (API and
worker, rows only), `cogore_backup` (`pg_read_all_data` and `REPLICATION`; the
`pg_hba.conf` file mount allows replication only for this role, only from
`dokploy-network`). `db-bootstrap` runs on each deploy. In the image stack,
`infra/postgres/initdb/10-cogore-roles.sh` runs it when the data volume is new.

## Alerts

- The backup service sends an email on a failed WAL upload, dump, base backup, expiry or
  drill, at most once per hour for each kind. It signs the request to the email Worker
  like the API does (`x-cogore-signature`, `EMAIL_WORKER_SECRET`) and sends from
  `play@mail.cogore.com` to `BACKUP_ALERT_EMAIL` (default `contact@cogore.com`). If the
  Worker does not answer, the alert is a log line only.
- Its health check fails when the loop stops, when WAL in the spool is older than 10
  minutes, or when no dump succeeded in 26 hours. Dokploy shows the service as unhealthy.
- Set `BACKUP_HEARTBEAT_URL` to a dead-man switch monitor. The service calls it after each
  nightly dump. The monitor alerts when the call does not come in 25 hours. This also
  covers a stopped host.
- On the Postgres service: `SELECT archived_count, failed_count, last_failed_wal FROM
  pg_stat_archiver`. A growing `failed_count` means the spool volume is missing or not
  writable (run a deploy: `wal-spool-init` fixes the owner).

## Keys

The server has only the public age keys (`BACKUP_AGE_RECIPIENTS`). Keep the private key
offline, with a second copy in a different place.

1. On a trusted computer: `age-keygen -o cogore-backup.key`. The output shows the public
   key (`age1...`).
2. Optional: make a second key pair for a second person. Put both public keys, comma
   separated, into `BACKUP_AGE_RECIPIENTS`. Either private key can then restore.
3. Store the private key in the password manager and on offline media. Never put it in
   Dokploy, GitHub or the repository.

Bucket: make `cogore-backups` private. Give the backup application key rights only to
this bucket (list, read, write, delete). Turn on object versioning for `cogore-private`
; it holds user boards.

## Commands on nc1

Dokploy keeps the clone of the Compose service in `/etc/dokploy/compose/<app name>/code`
with the environment in `infra/compose/.env`. Run the commands below in that folder as
root, with the Compose project name of the service (the App Name):

```sh
cd /etc/dokploy/compose/<app name>/code
dc() { docker compose -p <app name> --env-file infra/compose/.env -f infra/compose/docker-compose.dokploy.yml "$@"; }
```

`dc run` makes a new container from the same image and settings. Do not use `dc up` or
`dc down` here: Dokploy owns the stack.

## Monthly restore drill

Do this every month and after each change to `infra/postgres`. Record the date, the
object, the time and the result in the incident log.

1. On nc1, put the private key in a file with mode 0400, for example `/root/backup.key`.
2. Run the drill. It reads the bucket and changes nothing in production:

   ```sh
   dc run --rm --no-deps -v /root/backup.key:/run/secrets/backup-age-identity:ro \
     backup cogore-restore drill
   ```

   The drill restores the latest dump into a temporary server in the container, counts
   tables, migrations and users, and prints the time. It fails when the dump is empty or
   broken.
3. Each quarter, also do a point-in-time restore to a time into a scratch volume (steps
   1 to 5 of "Point-in-time restore" below, without stopping production).
4. Delete `/root/backup.key`.

`infra/postgres/test/backup-drill.sh` runs the same chain with Docker and a local S3
service (CI job `release-tools`). It also starts the official `postgres:18` image with the
Dokploy Args, the spool volume and the `pg_hba.conf` file of `infra/postgres/dokploy`,
then restores a base backup and the WAL to a time and checks the rows.

## Restore a dump

Use the newest good dump: `dc run --rm --no-deps backup cogore-restore list`.

1. Stop writes: `dc stop api worker`.
2. In the terminal of the Dokploy Postgres service, as the administrator and connected to
   the database `postgres`, make an empty database:
   `DROP DATABASE cogore WITH (FORCE); CREATE DATABASE cogore;`.
3. Make the roles and grants again: `dc run --rm --no-deps db-bootstrap`.
4. Restore as the owner (the password is `POSTGRES_OWNER_PASSWORD`):

   ```sh
   dc run --rm --no-deps -v /root/backup.key:/run/secrets/backup-age-identity:ro backup \
     cogore-restore dump latest 'postgresql://cogore_owner:<password>@<postgres host>/cogore'
   ```

5. Start the stack again: Deploy in Dokploy (or `dc start api worker`). Writes after the
   dump time are lost; tell the users.
6. Delete `/root/backup.key`.

## Point-in-time restore

Use it for the smallest loss (RPO 5 minutes). Use a dump when the WAL chain is broken.
Run the commands on nc1 with `dc` from "Commands on nc1", as root, with the key in
`/root/backup.key` (mode 0400).

1. Stop writes and backups: `dc stop api worker backup`.
2. Note the target time in UTC, before the damage, for example `2026-10-11 12:00:00+00`.
3. Prepare a new data folder from the newest base backup before the target time, in a
   scratch volume:

   ```sh
   dc run --rm --no-deps --user postgres \
     -v /root/backup.key:/run/secrets/backup-age-identity:ro -v cogore-restore:/restore \
     backup cogore-restore pitr latest /restore/data '2026-10-11 12:00:00+00'
   ```

   `latest` uses the newest base backup; give an object name from `cogore-restore list`
   for an older one.
4. Replay the WAL up to the target time in a temporary server (same image, same backup
   environment and key). It reads WAL with `cogore-wal-fetch`, stops at the target time
   and promotes:

   ```sh
   dc run --rm --no-deps --user postgres \
     -v /root/backup.key:/run/secrets/backup-age-identity:ro -v cogore-restore:/restore \
     --entrypoint bash backup -ec '
       postgres -D /restore/data -c listen_addresses= -k /tmp &
       until psql -h /tmp -U <admin> -d postgres -Atc "SELECT pg_is_in_recovery()" | grep -qx f; do sleep 2; done
       psql -h /tmp -U <admin> -d cogore -Atc "SELECT count(*) FROM users"
       pg_ctl -D /restore/data -m fast stop'
   ```

   `<admin>` is `POSTGRES_ADMIN_USER`. Check the data before the next step.
5. Remove the recovery lines that `cogore-restore pitr` added:
   `sed -i '/restore_command\|recovery_target\|archive_mode/d' /restore/data/postgresql.auto.conf`
   (in the same kind of `dc run` with the volume).
6. In Dokploy, stop the Postgres service. Copy its data volume first (`docker volume ls`:
   the volume that Dokploy mounts at `/var/lib/postgresql/18/docker`). Then replace its
   content with `/restore/data` (as root, `cp -a`, so the owner stays uid 999).
7. Start the Postgres service in Dokploy, then deploy the Compose service. Take a new base
   backup at once: `dc exec backup cogore-base-backup`. The old WAL chain ends at the
   target time; the restored server starts a new timeline.

## An existing database

`cogore-db-bootstrap` is safe to run again on a database with data. It makes missing
roles, sets the role passwords from the environment, and gives `cogore_app` the row
rights on the tables that exist. For base backups, the server must allow replication for
`cogore_backup` (the Dokploy `pg_hba.conf` file mount; in the image stack the line in
`$PGDATA/pg_hba.conf`, added by the init script on a new volume).

## Erasure and backups

A deleted account stays in encrypted backups until they expire after 30 days. A restore
can bring back accounts that were deleted after the backup time. Before the service opens
again, delete these accounts again with the deletion records of the privacy owner
(`docs/privacy/dsar-runbook.md`). If no record exists, the privacy owner decides before the
restored data goes live.
