#!/bin/sh
# Entry point of the release image (Dockerfile, target release). A Dokploy build from Git has
# no COGORE_REVISION build argument. Then this script takes the revision from release.json of
# the site files in the same image, so /healthz, the metrics and the release lock report the
# revision of the build.
set -eu
if [ -z "${COGORE_REVISION:-}" ]; then
  COGORE_REVISION="$(sed -n 's/^ *"revision": "\([0-9a-f]\{40\}\)",\{0,1\}$/\1/p' "${WEB_DIST_PATH:-/app/web}/release.json")"
  export COGORE_REVISION
fi
exec "$@"
