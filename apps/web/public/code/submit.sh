#!/bin/sh
# Cogore code practice: send the source files of this folder for review.
# Usage: curl -fsSL https://cogore.com/code/submit.sh | sh -s -- SESSION_ID UPLOAD_TOKEN [API_BASE] [--yes] [--notes TEXT]
# --yes sends the files with no question, for a coding agent or a script with no terminal.
# POSIX sh. Needs curl, awk and od. The last line starts the work, so a partial download does nothing.

cogore_fail() {
  printf 'Error: %s\n' "$1" >&2
  exit 1
}

cogore_kb() {
  awk -v n="$1" 'BEGIN { if (n < 1024) printf "%d B", n; else printf "%.1f KB", n / 1024 }'
}

cogore_list() {
  awk '{ s = $1; sub(/^[0-9]+ /, ""); if (s < 1024) t = sprintf("%d B", s); else t = sprintf("%.1f KB", s / 1024); printf "  %10s  %s\n", t, $0 }'
}

# Reads one line into cogore_reply. Under "curl | sh" the script is stdin, so read the terminal.
cogore_ask() {
  printf '%s' "$1"
  cogore_reply=
  if [ "$cogore_tty" = 1 ]; then
    IFS= read -r cogore_reply < /dev/tty || :
  else
    IFS= read -r cogore_reply || :
  fi
}

# Prints a JSON string body (no quotes) for the bytes on stdin. Exit 2: not UTF-8 text.
# With a limit ($1), it keeps that many characters and exits 3 if it cut the text.
cogore_encode() {
  od -An -v -tu1 | awk -v max="${1:-0}" -f "$cogore_tmp/encode.awk"
}

cogore_field() {
  tr -d '\n\r' < "$cogore_tmp/reply" |
    sed -n "s/.*\"$1\"[[:space:]]*:[[:space:]]*\"\\([^\"]*\\)\".*/\\1/p" |
    tr -d '\000-\037\177' | cut -c 1-300
}

cogore_write_awk() {
  cat > "$cogore_tmp/filter.awk" <<'AWK'
BEGIN {
  n = split("c h cc cpp cxx hpp hh hxx cs fs fsi fsx vb java kt kts scala sc groovy gradle go rs py pyi rb php swift m mm js mjs cjs jsx ts mts cts tsx vue svelte dart lua pl pm r jl ex exs erl hrl clj cljs cljc edn ml mli hs elm zig nim sol sh bash zsh fish ps1 psm1 bat cmd md markdown txt rst adoc json jsonc json5 yaml yml toml xml sql proto graphql gql html htm css scss sass less cmake", e, " ")
  for (i = 1; i <= n; i++) ext[e[i]] = 1
  n = split("makefile gnumakefile dockerfile containerfile gemfile rakefile justfile procfile go.mod", e, " ")
  for (i = 1; i <= n; i++) name[e[i]] = 1
  n = split(".git node_modules target dist build vendor venv .venv __pycache__ bin obj .idea .vscode", e, " ")
  for (i = 1; i <= n; i++) skip[e[i]] = 1
}
/^"/ { next }
{
  path = $0
  sub(/^\.\//, "", path)
  if (path == "") next
  low = tolower(path)
  n = split(low, part, "/")
  for (i = 1; i < n; i++) if (part[i] in skip) next
  base = part[n]
  if (base ~ /^\.env/ || base ~ /\.env$/ || base ~ /^id_(rsa|dsa|ecdsa|ed25519)/ || base ~ /\.(pem|key|p12|pfx|jks|keystore)$/ || base ~ /^\.(npmrc|pypirc|netrc|git-credentials)$/ || low ~ /secret/ || low ~ /credential/) { print "S " path; next }
  if (base ~ /lock\.(json|ya?ml)$/ || base ~ /shrinkwrap\.json$/ || base ~ /\.lock$/ || base == "go.sum") next
  if (base ~ /[.-]min\.[a-z0-9]+$/) next
  if (base in name) { print "K " path; next }
  if (match(base, /\.[^.]+$/) && (substr(base, RSTART + 1) in ext)) print "K " path
}
AWK
  cat > "$cogore_tmp/encode.awk" <<'AWK'
BEGIN {
  for (i = 32; i < 127; i++) c[i] = sprintf("%c", i)
  for (i = 1; i < 32; i++) c[i] = sprintf("\\u%04x", i)
  c[8] = "\\b"; c[9] = "\\t"; c[10] = "\\n"; c[12] = "\\f"; c[13] = "\\r"
  c[34] = "\\\""; c[92] = "\\\\"; c[127] = "\\u007f"
  need = 0; bad = 0; cut = 0; chars = 0; max += 0
}
bad || cut { next }
{
  out = ""
  for (i = 1; i <= NF; i++) {
    b = $i + 0
    if (need > 0) {
      if (b < 128 || b > 191) { bad = 1; break }
      cp = cp * 64 + b - 128
      need--
      if (need > 0) continue
      if (cp < low || (cp >= 55296 && cp <= 57343) || cp > 1114111) { bad = 1; break }
      if (cp < 65536) out = out sprintf("\\u%04x", cp)
      else { cp -= 65536; out = out sprintf("\\u%04x\\u%04x", 55296 + int(cp / 1024), 56320 + cp % 1024) }
      continue
    }
    if (max > 0 && chars >= max) { cut = 1; break }
    chars++
    if (b < 128) {
      if (b == 0) { bad = 1; break }
      out = out c[b]
    } else if (b >= 194 && b <= 223) { cp = b - 192; need = 1; low = 128 }
    else if (b >= 224 && b <= 239) { cp = b - 224; need = 2; low = 2048 }
    else if (b >= 240 && b <= 244) { cp = b - 240; need = 3; low = 65536 }
    else { bad = 1; break }
  }
  printf "%s", out
}
END { if (bad || need > 0) exit 2; if (cut) exit 3 }
AWK
}

cogore_submit() {
  LC_ALL=C
  export LC_ALL
  cogore_yes=0
  cogore_note=
  cogore_reply=
  left=$#
  while [ "$left" -gt 0 ]; do
    arg=$1
    shift
    left=$((left - 1))
    case $arg in
      --yes) cogore_yes=1 ;;
      --notes)
        [ "$left" -gt 0 ] || cogore_fail "--notes needs a text."
        cogore_note=$1
        shift
        left=$((left - 1))
        ;;
      --*) cogore_fail "Unknown option: $arg. Use --yes or --notes TEXT." ;;
      *) set -- "$@" "$arg" ;;
    esac
  done
  file_max=102400
  total_max=204800
  body_max=300000

  if [ $# -lt 2 ] || [ $# -gt 3 ]; then
    cogore_fail "Usage: sh submit.sh SESSION_ID UPLOAD_TOKEN [API_BASE] [--yes] [--notes TEXT]"
  fi
  session=$1
  token=$2
  api=${3:-https://api.cogore.com}
  # The session ID is a UUID. The upload token has 43 base64url characters.
  h='[0-9a-fA-F]'
  h4=$h$h$h$h
  case $session in
    $h4$h4-$h4-$h4-$h4-$h4$h4$h4) ;;
    *) cogore_fail "The session ID is not valid. Copy the command from the browser again." ;;
  esac
  case $token in
    *[!A-Za-z0-9_-]*) token= ;;
  esac
  if [ "${#token}" != 43 ]; then
    cogore_fail "The upload token is not valid. Copy the command from the browser again."
  fi
  case $api in
    *[!A-Za-z0-9._~:/?#@%+=,\;\&-]*) cogore_fail "The API address is not valid." ;;
    http://?* | https://?*) ;;
    *) cogore_fail "The API address must start with http:// or https://." ;;
  esac
  while :; do
    case $api in
      */) api=${api%/} ;;
      *) break ;;
    esac
  done

  for tool in curl awk od sed sort tr wc grep cut find mktemp; do
    command -v "$tool" > /dev/null 2>&1 || cogore_fail "The $tool command is missing. Install it and try again."
  done

  here=$(pwd -P)
  home=$(cd "${HOME:-/}" 2> /dev/null && pwd -P)
  if [ "$here" = / ] || [ "$here" = "$home" ]; then
    cogore_fail "Run this command in your project folder."
  fi

  if (: < /dev/tty) 2> /dev/null; then cogore_tty=1; else cogore_tty=0; fi

  cogore_tmp=$(mktemp -d "${TMPDIR:-/tmp}/cogore.XXXXXX") || cogore_fail "Cannot make a temporary folder."
  trap 'rm -rf "$cogore_tmp"' EXIT
  trap 'exit 130' INT TERM HUP
  cogore_write_awk

  if command -v git > /dev/null 2>&1 && git rev-parse --is-inside-work-tree > /dev/null 2>&1; then
    git -c core.quotePath=false ls-files --cached --others --exclude-standard > "$cogore_tmp/list" 2> /dev/null ||
      cogore_fail "Git cannot list the files in this folder."
  else
    find . \( -type d \( -name .git -o -name node_modules -o -name target -o -name dist -o -name build \
      -o -name vendor -o -name venv -o -name .venv -o -name __pycache__ -o -name bin -o -name obj \
      -o -name .idea -o -name .vscode \) -prune \) -o -type f -print > "$cogore_tmp/list" 2> /dev/null
  fi
  awk -f "$cogore_tmp/filter.awk" "$cogore_tmp/list" | sort -u > "$cogore_tmp/kept"

  count=0
  total=0
  over=0
  : > "$cogore_tmp/sizes"
  while IFS= read -r line; do
    path=${line#? }
    case $line in
      S*)
        printf 'Skipped, may hold a secret: %s\n' "$path"
        continue
        ;;
    esac
    if [ -L "$path" ] || [ ! -f "$path" ]; then continue; fi
    size=$(wc -c < "$path" 2> /dev/null | tr -d ' \t')
    case $size in '' | *[!0-9]*) continue ;; esac
    if [ "$size" -gt "$file_max" ]; then
      printf 'Skipped, larger than 100 KB: %s\n' "$path"
      continue
    fi
    if [ "$over" = 1 ]; then
      total=$((total + size))
      printf '%s %s\n' "$size" "$path" >> "$cogore_tmp/sizes"
      continue
    fi
    if grep -q -e '-----BEGIN [A-Z ]*PRIVATE KEY' < "$path" 2> /dev/null; then
      printf 'Skipped, may hold a secret: %s\n' "$path"
      continue
    fi
    n=$((count + 1))
    cogore_encode < "$path" > "$cogore_tmp/c$n" || continue
    printf '%s' "$path" | cogore_encode > "$cogore_tmp/p$n" || continue
    count=$n
    total=$((total + size))
    printf '%s %s\n' "$size" "$path" >> "$cogore_tmp/sizes"
    if [ "$total" -gt "$total_max" ]; then over=1; fi
  done < "$cogore_tmp/kept"

  if [ "$over" = 1 ]; then
    echo "Largest files:"
    sort -rn "$cogore_tmp/sizes" | head -n 10 | cogore_list
    cogore_fail "The files are $(cogore_kb "$total"). The limit is 200 KB. Remove the largest files or add them to .gitignore."
  fi
  if [ "$count" = 0 ]; then
    cogore_fail "No source files found in this folder."
  fi

  echo "Files to send:"
  cogore_list < "$cogore_tmp/sizes"
  if [ "$count" = 1 ]; then noun=file; else noun=files; fi
  printf 'Total: %s %s, %s\n' "$count" "$noun" "$(cogore_kb "$total")"

  if [ "$cogore_yes" = 0 ]; then
    cogore_ask "Send these files to Cogore for AI review? [y/N] "
    case $cogore_reply in
      y | Y | yes | Yes | YES) ;;
      *)
        echo "Nothing was sent."
        if [ "$cogore_tty" = 0 ] && [ -z "$cogore_reply" ]; then
          echo "No terminal can answer. If the owner of the files agrees, run the command again with --yes at the end."
        fi
        exit 1
        ;;
    esac
  fi
  cogore_reply=$cogore_note
  if [ "$cogore_yes" = 0 ] && [ -z "$cogore_reply" ]; then
    cogore_ask "Notes for the reviewer (optional): "
  fi
  if [ -n "$cogore_reply" ]; then
    printf '%s' "$cogore_reply" | cogore_encode 2000 > "$cogore_tmp/notes"
    case $? in
      0) ;;
      3) echo "The notes were cut to 2000 characters." ;;
      *)
        echo "The notes are not valid text. They will not be sent."
        rm -f "$cogore_tmp/notes"
        ;;
    esac
  fi

  {
    printf '{"files":['
    i=1
    while [ "$i" -le "$count" ]; do
      if [ "$i" -gt 1 ]; then printf ','; fi
      printf '{"path":"'
      cat "$cogore_tmp/p$i"
      printf '","content":"'
      cat "$cogore_tmp/c$i"
      printf '"}'
      i=$((i + 1))
    done
    printf ']'
    if [ -s "$cogore_tmp/notes" ]; then
      printf ',"notes":"'
      cat "$cogore_tmp/notes"
      printf '"'
    fi
    printf ',"consent":true}'
  } > "$cogore_tmp/body.json"
  body_size=$(wc -c < "$cogore_tmp/body.json" | tr -d ' \t')
  if [ "$body_size" -gt "$body_max" ]; then
    cogore_fail "The upload is too large after encoding. Remove some files and try again."
  fi

  echo "Sending..."
  status=$(curl -sS --proto '=http,https' --connect-timeout 20 --max-time 180 -X POST \
    -H "Authorization: Bearer $token" -H "Content-Type: application/json" -H "Accept: application/json" \
    --data-binary "@$cogore_tmp/body.json" -o "$cogore_tmp/reply" -w '%{http_code}' \
    "$api/v1/code/sessions/$session/bundle" 2> /dev/null) ||
    cogore_fail "Cannot connect to $api. Check your connection and try again."
  case $status in
    2??)
      result=$(cogore_field status)
      if [ "$result" = failed ]; then
        cogore_fail "Review is not available now. Go back to the browser."
      fi
      printf 'Sent %s %s. Status: %s.\n' "$count" "$noun" "${result:-received}"
      echo "Go back to the browser tab."
      ;;
    429) cogore_fail "No reviews left today. Try again tomorrow." ;;
    *)
      message=$(cogore_field error)
      [ -n "$message" ] || message=$(cogore_field detail)
      [ -n "$message" ] || message="The upload failed."
      cogore_fail "$message (HTTP $status)"
      ;;
  esac
}

cogore_submit "$@"
