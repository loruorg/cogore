#!/usr/bin/env bash
# Runs once, when the Postgres data volume is new (docker-entrypoint-initdb.d), for the
# stack in infra/compose/docker-compose.prod.yml. Roles and grants: bin/cogore-db-bootstrap.
#   postgres       superuser, only for the operator. POSTGRES_PASSWORD.
# For a volume that exists already, run cogore-db-bootstrap by hand (docs/runbooks/backup-restore.md).
set -euo pipefail
PGUSER="${POSTGRES_USER:-postgres}" COGORE_DATABASE="${POSTGRES_DB:-cogore}" \
  COGORE_BACKUP_REPLICATION=on /usr/local/bin/cogore-db-bootstrap

# Base backups stream over the replication protocol from the backup service.
if [ -n "${PGDATA:-}" ] && ! grep -q "cogore_backup" "$PGDATA/pg_hba.conf"; then
  echo "host replication cogore_backup samenet scram-sha-256" >>"$PGDATA/pg_hba.conf"
fi
