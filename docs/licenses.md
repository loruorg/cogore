# Dependency licenses

Cogore source uses MIT. The Trace, Geist and Geist Mono fonts use OFL-1.1. Dependency notices keep their original licenses.

## Allowed licenses

- JavaScript: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, 0BSD, Zlib, CC0-1.0, OFL-1.1, Unicode-3.0, CC-BY-4.0, BlueOak-1.0.0 and Python-2.0. The list is in `tools/license-check.mjs`.
- Rust: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, CC0-1.0, OFL-1.1, Unicode-3.0, MIT-0, 0BSD and BSL-1.0. CDLA-Permissive-2.0 is allowed only for `webpki-root-certs` 1.0.12. The list is in `deny.toml`.
- GPL and AGPL are not allowed in shipped code or on the server.

Some build and test tools (axe and the Tailwind CSS pipeline) use MPL-2.0. They stay out of the shipped bundle. The bundle audit in the web build reads the modules that the build emits and fails on any MPL module. The MPL does not change the license of new files that contain no MPL code. See the official [MPL FAQ](https://www.mozilla.org/en-US/MPL/2.0/FAQ/).

## Checks

- `pnpm license:check` checks installed packages and the modules of the last web build. Run `pnpm build` first. `pnpm check` runs both.
- The `security` CI job runs cargo-deny, cargo-audit, `pnpm audit --prod`, OSV Scanner and Gitleaks. It runs every week and on manual dispatch.

The scanner settings are in `deny.toml`, `.cargo/audit.toml`, `osv-scanner.toml` and `.gitleaks.toml`.

## Exceptions

Three advisories have an exception. Review by: 2027-03-29. All come from `webauthn_rp` 0.3.0, the newest release of the passkey library. The server uses it only to check public passkey signatures:

- [RUSTSEC-2023-0071](https://rustsec.org/advisories/RUSTSEC-2023-0071.html) (`rsa` 0.9.10): leaks a private RSA key through timing. The server has no private RSA key and does not offer RS256 for new passkeys.
- [RUSTSEC-2026-0387](https://rustsec.org/advisories/RUSTSEC-2026-0387.html) (`crypto-bigint` 0.5.5): leaks secret numbers through timing. A signature check has no secret numbers.
- [RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html) (`curve25519-dalek` 4.1.3): wrong results in the AVX-512 code. Version 4.1.3 has that code only on nightly Rust, and `rust-toolchain.toml` pins a stable version.

Remove them when `webauthn_rp` moves to safe versions, or when a passkey library with an allowed license replaces it.

`.gitleaks.toml` allows a small set of public values at exact file paths: V1 archive hashes and translation field names in a test fixture. Each allowance matches both the value and the path. `.gitleaksignore` lists single findings by commit: a test token, an example key in a blog post and the public IndexNow key.

`renovate.json` enables SHA digest updates for GitHub Actions. Each update needs review before merge.
