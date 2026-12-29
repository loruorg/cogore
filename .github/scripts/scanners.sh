#!/usr/bin/env bash
set -euo pipefail
mkdir -p "$RUNNER_TEMP/bin"
cd "$RUNNER_TEMP/bin"
fetch() {
  curl --retry 3 -fsSL -o "$1" "$2"
  printf '%s  %s\n' "$3" "$1" | sha256sum -c -
}

fetch deny.tgz https://github.com/EmbarkStudios/cargo-deny/releases/download/0.20.2/cargo-deny-0.20.2-x86_64-unknown-linux-musl.tar.gz 9f12ed4c49936e09b48bf862b595cde2fe64fcbd9d74dfacac6131ca824c8d5f
tar --strip-components=1 -xzf deny.tgz cargo-deny-0.20.2-x86_64-unknown-linux-musl/cargo-deny
fetch audit.tgz https://github.com/rustsec/rustsec/releases/download/cargo-audit/v0.22.2/cargo-audit-x86_64-unknown-linux-gnu-v0.22.2.tgz ab28a1bdb54db4d5d8ad5981cf1f959410370b3d28250dbd35f6a44248620e39
tar --strip-components=1 -xzf audit.tgz cargo-audit-x86_64-unknown-linux-gnu-v0.22.2/cargo-audit
fetch osv-scanner https://github.com/google/osv-scanner/releases/download/v2.6.0/osv-scanner_linux_amd64 ca69b3d3cd08f889a49dc0a383122f71cc528b83803671df5fd874d97485b108
fetch gitleaks.tar.gz https://github.com/gitleaks/gitleaks/releases/download/v8.30.1/gitleaks_8.30.1_linux_x64.tar.gz 551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb
tar -xzf gitleaks.tar.gz gitleaks
chmod +x osv-scanner
echo "$RUNNER_TEMP/bin" >> "$GITHUB_PATH"
