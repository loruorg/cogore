#!/usr/bin/env bash
# Starts a deploy of the Compose service "cogore" on Dokploy. HOOK is its deploy webhook.
set -euo pipefail
# The watch path of the service is .dokploy-deploy, a file that no commit changes, so a push
# itself starts no deploy before the images exist.
body="$(jq -n --arg sha "$GITHUB_SHA" --arg msg "$(git log -1 --format=%s)" \
  '{ref: "refs/heads/main", after: $sha, head_commit: {id: $sha, message: $msg},
    commits: [{added: [], removed: [], modified: [".dokploy-deploy"]}]}')"
answer="$(mktemp)"
# A refused call (watch path, branch) answers 301, so check the code and not only -f.
code="$(curl -sS -o "$answer" -w '%{http_code}' -X POST "$HOOK" \
  -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' --data "$body")"
test "$code" = 200 || { echo "::error::Dokploy answered $code"; exit 1; }
