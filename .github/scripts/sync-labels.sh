#!/usr/bin/env bash
set -euo pipefail

labels=repos/loruorg/cogore/labels
existing="$(gh api --paginate --slurp "$labels" | jq 'add')"
jq -c '.[]' "$(dirname "$0")/labels.json" | while read -r label; do
  name="$(jq -r .name <<<"$label")"
  if jq -e --arg name "$name" 'any(.name == $name)' <<<"$existing" >/dev/null; then
    gh api -X PATCH "$labels/$name" --input - --jq '[.id,.name,.color]' <<<"$label"
  else
    gh api -X POST "$labels" --input - --jq '[.id,.name,.color]' <<<"$label"
  fi
done
