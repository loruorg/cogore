#!/bin/sh
# End-to-end backup test with Docker: WAL archive, nightly dump, base backup, restore
# drill and point-in-time restore against a local S3 test service. No account is used.
# Run: sh infra/postgres/test/backup-drill.sh   (or COGORE_BACKUP_E2E=1 node --test ...)
set -eu
root="$(cd "$(dirname "$0")/../../.." && pwd)"
id="cogore-backup-test-$$"
image="${COGORE_POSTGRES_TEST_IMAGE:-cogore-postgres:test}"
# Local S3 test service (Apache-2.0), v1.9.0. It keeps the objects in a tmpfs.
s3_image="versity/versitygw@sha256:eb7f786fcd91e72194e48fcf1ac16302d686bf8e3a71434bdbc067a6efd3fdc7"
keys="$(mktemp -d)"
cleanup() {
  docker rm -f "$id-pg" "$id-s3" "$id-pitr" "$id-loop" "$id-dok" "$id-dok-loop" >/dev/null 2>&1 || true
  docker volume rm "$id-spool" "$id-data" "$id-dokspool" >/dev/null 2>&1 || true
  docker network rm "$id" >/dev/null 2>&1 || true
  rm -rf "$keys"
}
trap cleanup EXIT
step() { printf '\n== %s\n' "$1"; }

step "build $image"
docker build --quiet -t "$image" -f "$root/infra/postgres/Dockerfile" "$root/infra/postgres" >/dev/null

docker network create "$id" >/dev/null
docker volume create "$id-spool" >/dev/null
docker volume create "$id-data" >/dev/null

step "start the S3 test service"
docker run -d --name "$id-s3" --network "$id" --tmpfs /data --entrypoint versitygw "$s3_image" \
  --access cogore-test --secret local-test-only --region auto --port :9000 posix /data >/dev/null

step "make a test age key (test only, deleted at the end)"
docker run --rm --entrypoint age-keygen "$image" >"$keys/identity" 2>/dev/null
chmod 644 "$keys/identity"
recipient="$(sed -n 's/^# public key: //p' "$keys/identity")"

step "start Postgres with WAL archiving"
docker run -d --name "$id-pg" --network "$id" \
  -e POSTGRES_PASSWORD=local-test-only -e POSTGRES_DB=cogore \
  -e POSTGRES_OWNER_PASSWORD=owner-test-only -e POSTGRES_APP_PASSWORD=app-test-only \
  -e POSTGRES_BACKUP_PASSWORD=backup-test-only \
  -v "$id-spool:/var/lib/cogore/wal-spool" "$image" postgres -c archive_mode=on \
  -c "archive_command=/usr/local/bin/cogore-wal-spool %p %f" -c archive_timeout=60 >/dev/null
i=0
until docker exec "$id-pg" pg_isready -U postgres -d cogore -h 127.0.0.1 >/dev/null 2>&1; do
  i=$((i + 1)); [ "$i" -lt 60 ] || { docker logs "$id-pg"; exit 1; }; sleep 1
done
sleep 2

sql() { # role password sql
  docker exec -e PGPASSWORD="$2" "$id-pg" psql -h 127.0.0.1 -U "$1" -d cogore -v ON_ERROR_STOP=1 -Atq -c "$3"
}
step "roles: the owner changes the schema, the app role only writes rows"
sql cogore_owner owner-test-only "CREATE TABLE _sqlx_migrations(version bigint PRIMARY KEY, success boolean NOT NULL); INSERT INTO _sqlx_migrations VALUES (1, true); CREATE TABLE users(id bigserial PRIMARY KEY, note text); CREATE EXTENSION IF NOT EXISTS citext;"
sql cogore_app app-test-only "INSERT INTO users(note) VALUES ('before-dump')"
if sql cogore_app app-test-only "CREATE TABLE app_ddl(id int)" 2>/dev/null; then
  echo "FAIL: the app role can create a table"; exit 1
fi
if sql cogore_app app-test-only "DROP TABLE users" 2>/dev/null; then
  echo "FAIL: the app role can drop a table"; exit 1
fi

backup() { # command...
  docker run --rm --network "$id" --user postgres \
    -e PGHOST="$id-pg" -e PGDATABASE=cogore -e PGUSER=cogore_backup -e PGPASSWORD=backup-test-only \
    -e BACKUP_S3_ENDPOINT="http://$id-s3:9000" -e BACKUP_S3_PROVIDER=Other \
    -e BACKUP_S3_ACCESS_KEY_ID=cogore-test -e BACKUP_S3_SECRET_ACCESS_KEY=local-test-only \
    -e BACKUP_BUCKET=cogore-backups -e BACKUP_PREFIX=test -e BACKUP_AGE_RECIPIENTS="$recipient" \
    -e BACKUP_STATE_DIR=/tmp/state \
    -v "$id-spool:/var/lib/cogore/wal-spool" \
    -v "$keys/identity:/run/secrets/backup-age-identity:ro" \
    "$image" "$@"
}
step "bucket, dump, base backup"
# shellcheck disable=SC2016 # The container expands the variable.
backup bash -c 'source /usr/local/bin/cogore-backup-lib; RCLONE_CONFIG_BACKUP_NO_CHECK_BUCKET=false rclone mkdir "backup:$BACKUP_BUCKET"'
backup cogore-dump
backup cogore-base-backup
sql cogore_app app-test-only "INSERT INTO users(note) VALUES ('after-base')"
sql postgres local-test-only "SELECT pg_switch_wal()" >/dev/null
sleep 2
step "upload the WAL spool"
backup cogore-backup-run push
backup cogore-restore list

step "restore drill from the latest dump"
backup cogore-restore drill | tee "$keys/drill.log"
grep -q "Drill passed" "$keys/drill.log"

step "point-in-time restore from the base backup and the WAL archive"
docker run --name "$id-pitr" --network "$id" --user postgres \
  -e BACKUP_S3_ENDPOINT="http://$id-s3:9000" -e BACKUP_S3_PROVIDER=Other \
  -e BACKUP_S3_ACCESS_KEY_ID=cogore-test -e BACKUP_S3_SECRET_ACCESS_KEY=local-test-only \
  -e BACKUP_BUCKET=cogore-backups -e BACKUP_PREFIX=test \
  -v "$keys/identity:/run/secrets/backup-age-identity:ro" \
  --entrypoint bash "$image" -ec '
    cogore-restore pitr latest /tmp/pitr
    postgres -D /tmp/pitr -c listen_addresses= -k /tmp >/tmp/pitr.log 2>&1 &
    for i in $(seq 1 60); do
      if psql -h /tmp -U postgres -d cogore -Atc "SELECT pg_is_in_recovery()" 2>/dev/null | grep -qx f; then break; fi
      sleep 1
    done
    psql -h /tmp -U postgres -d cogore -Atc "SELECT string_agg(note, chr(44) ORDER BY id) FROM users"
  ' | tee "$keys/pitr.log"
grep -q "before-dump,after-base" "$keys/pitr.log"

step "the backup service loop runs, reports healthy and stops on SIGTERM"
docker run -d --name "$id-loop" --network "$id" --user postgres --init \
  -e PGHOST="$id-pg" -e PGDATABASE=cogore -e PGUSER=cogore_backup -e PGPASSWORD=backup-test-only \
  -e BACKUP_S3_ENDPOINT="http://$id-s3:9000" -e BACKUP_S3_PROVIDER=Other \
  -e BACKUP_S3_ACCESS_KEY_ID=cogore-test -e BACKUP_S3_SECRET_ACCESS_KEY=local-test-only \
  -e BACKUP_BUCKET=cogore-backups -e BACKUP_PREFIX=test -e BACKUP_AGE_RECIPIENTS="$recipient" \
  -e BACKUP_DUMP_HOUR_UTC=00 \
  -v "$id-spool:/var/lib/cogore/wal-spool" "$image" cogore-backup-run >/dev/null
i=0
until docker exec "$id-loop" cogore-backup-check >/dev/null 2>&1; do
  i=$((i + 1)); [ "$i" -lt 60 ] || { docker logs "$id-loop"; exit 1; }; sleep 1
done
sleep 8
docker stop --time 60 "$id-loop" >/dev/null
[ "$(docker inspect --format '{{.State.ExitCode}}' "$id-loop")" = 0 ] || { docker logs "$id-loop"; exit 1; }
docker logs "$id-loop" 2>&1 | grep -q '"event":"backup.stop"'
backup cogore-backup-prune
backup cogore-restore list | grep -c "dump.zst.age" | grep -qx 2

step "Dokploy flow: official postgres:18 with the Dokploy arguments, spool volume and pg_hba file"
official="$(sed -n 's/^FROM \(postgres:[^ ]*\).*/\1/p' "$root/infra/postgres/Dockerfile")"
subnet="$(docker network inspect "$id" --format '{{(index .IPAM.Config 0).Subnet}}')"
# The pg_hba.conf file mount of docs/deploy.md, with the subnet of this test network.
sed "s|10\.0\.1\.0/24|$subnet|" "$root/infra/postgres/dokploy/pg_hba.conf" >"$keys/pg_hba.conf"
chmod 644 "$keys/pg_hba.conf"
docker volume create "$id-dokspool" >/dev/null
# Service wal-spool-init: the new volume belongs to root until this step.
docker run --rm --user root -v "$id-dokspool:/var/lib/cogore/wal-spool" --entrypoint /bin/sh "$image" \
  -ec 'chown postgres:postgres /var/lib/cogore/wal-spool && chmod 0700 /var/lib/cogore/wal-spool'
# The Args of the Dokploy service, one per line (infra/postgres/dokploy/args.txt).
set --
while IFS= read -r line; do set -- "$@" "$line"; done <"$root/infra/postgres/dokploy/args.txt"
docker run -d --name "$id-dok" --network "$id" -e POSTGRES_USER=cogore_admin \
  -e POSTGRES_PASSWORD=admin-test-only -e POSTGRES_DB=cogore \
  -v "$id-dokspool:/var/lib/cogore/wal-spool" \
  -v "$keys/pg_hba.conf:/etc/postgresql/cogore/pg_hba.conf:ro" "$official" "$@" >/dev/null
bootstrap() {
  docker run --rm --network "$id" --user postgres \
    -e PGHOST="$id-dok" -e PGUSER=cogore_admin -e PGPASSWORD=admin-test-only \
    -e COGORE_DATABASE=cogore -e COGORE_BACKUP_REPLICATION=on -e POSTGRES_OWNER_PASSWORD=owner-test-only \
    -e POSTGRES_APP_PASSWORD=app-test-only -e POSTGRES_BACKUP_PASSWORD=backup-test-only \
    "$image" cogore-db-bootstrap
}
bootstrap >/dev/null
bootstrap | grep -q '"event":"db.bootstrap"'
dok() { # role password sql
  docker exec -e PGPASSWORD="$2" "$id-dok" psql -h 127.0.0.1 -U "$1" -d cogore -v ON_ERROR_STOP=1 -Atq -c "$3"
}
[ "$(dok cogore_admin admin-test-only "SHOW archive_mode")" = on ]
[ "$(dok cogore_admin admin-test-only "SHOW hba_file")" = /etc/postgresql/cogore/pg_hba.conf ]
dok cogore_owner owner-test-only "CREATE TABLE _sqlx_migrations(version bigint PRIMARY KEY, success boolean NOT NULL); INSERT INTO _sqlx_migrations VALUES (1, true); CREATE TABLE users(id bigserial PRIMARY KEY, email citext);"
dok cogore_app app-test-only "INSERT INTO users(email) VALUES ('Dokploy@example.test')"
if dok cogore_app app-test-only "CREATE TABLE app_ddl(id int)" 2>/dev/null; then
  echo "FAIL: the app role can create a table"; exit 1
fi
[ "$(dok cogore_admin admin-test-only "SELECT rolreplication FROM pg_roles WHERE rolname = 'cogore_backup'")" = t ]
[ "$(dok cogore_admin admin-test-only "SELECT pg_get_userbyid(datdba) FROM pg_database WHERE datname = 'cogore'")" = cogore_owner ]
dok cogore_admin admin-test-only "SELECT pg_switch_wal()" >/dev/null
docker run -d --name "$id-dok-loop" --network "$id" --user postgres --init \
  -e PGHOST="$id-dok" -e PGDATABASE=cogore -e PGUSER=cogore_backup -e PGPASSWORD=backup-test-only \
  -e BACKUP_S3_ENDPOINT="http://$id-s3:9000" -e BACKUP_S3_PROVIDER=Other \
  -e BACKUP_S3_ACCESS_KEY_ID=cogore-test -e BACKUP_S3_SECRET_ACCESS_KEY=local-test-only \
  -e BACKUP_BUCKET=cogore-backups -e BACKUP_PREFIX=dokploy -e BACKUP_AGE_RECIPIENTS="$recipient" \
  -e BACKUP_DUMP_HOUR_UTC=00 -e BACKUP_WAL=on \
  -v "$id-dokspool:/var/lib/cogore/wal-spool" "$image" cogore-backup-run >/dev/null
i=0
until docker logs "$id-dok-loop" 2>&1 | grep -q '"event":"backup.base"'; do
  i=$((i + 1)); [ "$i" -lt 180 ] || { docker logs "$id-dok-loop"; exit 1; }; sleep 1
done
docker exec "$id-dok-loop" cogore-backup-check
dok cogore_app app-test-only "INSERT INTO users(email) VALUES ('after-base@example.test')"
sleep 2
target="$(dok cogore_admin admin-test-only "SELECT now()")"
sleep 2
dok cogore_app app-test-only "INSERT INTO users(email) VALUES ('after-target@example.test')"
dok cogore_admin admin-test-only "SELECT pg_switch_wal()" >/dev/null
sleep 2
# The loop uploads the spool once more when it stops.
docker stop --time 60 "$id-dok-loop" >/dev/null
[ "$(docker inspect --format '{{.State.ExitCode}}' "$id-dok-loop")" = 0 ] || { docker logs "$id-dok-loop"; exit 1; }
docker logs "$id-dok-loop" 2>&1 | grep -q 'WAL on'
dokbackup() { # command...
  docker run --rm --network "$id" --user postgres \
    -e BACKUP_S3_ENDPOINT="http://$id-s3:9000" -e BACKUP_S3_PROVIDER=Other \
    -e BACKUP_S3_ACCESS_KEY_ID=cogore-test -e BACKUP_S3_SECRET_ACCESS_KEY=local-test-only \
    -e BACKUP_BUCKET=cogore-backups -e BACKUP_PREFIX=dokploy \
    -v "$keys/identity:/run/secrets/backup-age-identity:ro" "$image" "$@"
}
dokbackup cogore-restore list >"$keys/dok-list.log"
grep -q "base/" "$keys/dok-list.log" || grep -q "tar.zst.age" "$keys/dok-list.log"
if grep -q "== wal: 0 files" "$keys/dok-list.log"; then
  echo "FAIL: no WAL from the Dokploy archive_command"; exit 1
fi
# Point-in-time restore: the base backup and the WAL up to the target time.
docker run --rm --network "$id" --user postgres \
  -e BACKUP_S3_ENDPOINT="http://$id-s3:9000" -e BACKUP_S3_PROVIDER=Other \
  -e BACKUP_S3_ACCESS_KEY_ID=cogore-test -e BACKUP_S3_SECRET_ACCESS_KEY=local-test-only \
  -e BACKUP_BUCKET=cogore-backups -e BACKUP_PREFIX=dokploy -e TARGET="$target" \
  -v "$keys/identity:/run/secrets/backup-age-identity:ro" \
  --entrypoint bash "$image" -ec '
    cogore-restore pitr latest /tmp/pitr "$TARGET" >/dev/null
    postgres -D /tmp/pitr -c listen_addresses= -k /tmp >/tmp/pitr.log 2>&1 &
    for i in $(seq 1 90); do
      if psql -h /tmp -U cogore_admin -d cogore -Atc "SELECT pg_is_in_recovery()" 2>/dev/null | grep -qx f; then break; fi
      sleep 1
    done
    psql -h /tmp -U cogore_admin -d cogore -Atc "SELECT string_agg(email::text, chr(44) ORDER BY id) FROM users"
  ' | tee "$keys/dok-pitr.log"
grep -qx "Dokploy@example.test,after-base@example.test" "$keys/dok-pitr.log"
# The runbook restore: an empty database, db-bootstrap, then the dump as the owner.
docker exec -e PGPASSWORD=admin-test-only "$id-dok" psql -h 127.0.0.1 -U cogore_admin -d postgres \
  -v ON_ERROR_STOP=1 -q -c "DROP DATABASE cogore WITH (FORCE)" -c "CREATE DATABASE cogore"
bootstrap >/dev/null
dokbackup cogore-restore dump latest "postgresql://cogore_owner:owner-test-only@$id-dok/cogore"
[ "$(dok cogore_app app-test-only "SELECT email FROM users ORDER BY id LIMIT 1")" = "Dokploy@example.test" ]
dok cogore_app app-test-only "INSERT INTO users(email) VALUES ('after-restore@example.test')"

step "secrets stay out of the bucket names and logs"
if grep -R "local-test-only\|AGE-SECRET-KEY" "$keys/drill.log" "$keys/pitr.log"; then
  echo "FAIL: a secret is in the output"; exit 1
fi
echo "Backup drill test passed."
