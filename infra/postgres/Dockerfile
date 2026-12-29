# Cogore Postgres image: the official Postgres 18 image plus the backup tools.
# The same image runs two services in infra/compose/docker-compose.prod.yml:
#   postgres  the database; archive_command copies WAL into the spool volume
#   backup    uploads the spool, nightly dumps, weekly base backups, restore drills
# Build: docker build -f infra/postgres/Dockerfile infra/postgres
# postgres:18 (18.6, Debian 13). Update the tag comment with the digest.
FROM postgres:18@sha256:5a5a84b19854a9ffaa54082c166ff4ec27473a361e496e5ea167f298f2da9722
RUN apt-get update \
  && apt-get install --yes --no-install-recommends age ca-certificates curl openssl rclone zstd \
  && rm -rf /var/lib/apt/lists/* \
  && install -d -o postgres -g postgres -m 0700 /var/lib/cogore/wal-spool /var/lib/cogore/backup-state
# Fixed modes: the scripts must work for the postgres user whatever the umask of the checkout.
COPY --chmod=0755 bin/ /usr/local/bin/
COPY --chmod=0755 initdb/ /docker-entrypoint-initdb.d/
ARG COGORE_REVISION=unknown
LABEL org.opencontainers.image.title="cogore-postgres" \
  org.opencontainers.image.description="Postgres 18 with Cogore WAL archiving and encrypted backups" \
  org.opencontainers.image.licenses="MIT" \
  org.opencontainers.image.revision="${COGORE_REVISION}"
