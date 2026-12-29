# Cogore images (docs/release.md, docs/deploy.md).
#   runtime           the API and worker programs only: local Compose and tests (default)
#   release           runtime plus the built site, the content packs, the content source and
#                     the glossary, for staging and production
#   site              the release build of the site (stage site-build)
#   programs          the API and worker programs (stage build)
#   render-font-test  share card font proof (CI)
# A named build context replaces the stage site or programs with a folder. The workflow
# release-image.yml builds both in parallel jobs, then gives them to the target release:
#   --build-context site=.local/release-build/prod/dist --build-context programs=DIR
# The site stage reads the revision from .git, or from the build argument COGORE_REVISION.
# Infra/compose/Dockerfile.dockerignore keeps .git in the build context.
# Build limits: CARGO_BUILD_JOBS (parallel Rust jobs; unset means one per core) and
# COGORE_NODE_MEMORY_MB (Node heap of the site build). All Rust work uses one locked target
# cache, so only one Cargo build runs at a time. Cache mounts keep the Cargo registry, the
# target folder and the pnpm store between builds. The heavy steps (Cargo builds, the WASM
# tools and tools/release-build.mjs) run with the lowest CPU priority (nice 19) and the idle
# disk class (ionice -c 3), so the other apps on a shared host keep their share. The
# priority does not change the build output.
# Base images are pinned by digest; the tag names the version for updates.
FROM rust:1.99.0-trixie@sha256:6ff07edce8775d0f64be7aba9197229407301bddf2054d62c27b541a6238a181 AS rust
FROM node:22.24.0-trixie-slim@sha256:45721e27b64d8e502e2f73c1662ecc4ec1e21da6c750402cbff7b508b4e42298 AS node

# The components and targets of rust-toolchain.toml, in one cached layer.
FROM rust AS toolchain
RUN rustup component add rustfmt clippy && rustup target add wasm32-unknown-unknown
# ionice is in util-linux (an essential package of the base image). Install it if it is missing.
RUN command -v ionice >/dev/null 2>&1 \
  || (apt-get update && apt-get install --yes --no-install-recommends util-linux && rm -rf /var/lib/apt/lists/*)
WORKDIR /app

FROM toolchain AS source
COPY . .

# Cargo decides by file time whether the cached target folder is current. New times on
# every source file make it compile the workspace crates again (the dependencies stay
# cached), so an old file time in the build context can never give a stale program.
FROM source AS build
ARG CARGO_BUILD_JOBS
RUN --mount=type=cache,id=cogore-cargo-registry,target=/usr/local/cargo/registry \
  --mount=type=cache,id=cogore-cargo-git,target=/usr/local/cargo/git \
  --mount=type=cache,id=cogore-target,target=/app/target,sharing=locked \
  find . \( -name node_modules -o -path ./target -o -path ./.git \) -prune -o -type f -exec touch {} + \
  && nice -n 19 ionice -c 3 -t cargo build --release --locked --package cogore-api --package cogore-worker \
  && mkdir -p /out \
  && cp target/release/cogore-api target/release/cogore-worker /out/

FROM source AS build-render
RUN nice -n 19 ionice -c 3 -t cargo +1.99.0 build --jobs 4 --release --locked --package cogore-render --bin font-proof --bin card-proof

# Node, pnpm and the WASM tools (Binaryen, wasm-bindgen-cli). This layer changes only with
# Cargo.lock or the tool pins.
FROM toolchain AS site-tools
COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=node /usr/local/lib/node_modules/npm /usr/local/lib/node_modules/npm
ENV NPM_CONFIG_UPDATE_NOTIFIER=false \
  NPM_CONFIG_FUND=false \
  NPM_CONFIG_AUDIT=false
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
  && npm install --global pnpm@12.11.2 \
  && git config --system --add safe.directory /app
COPY Cargo.lock ./
COPY tools/setup.mjs tools/
COPY packages/sim/install-tools.mjs packages/sim/toolchain.json packages/sim/
ARG CARGO_BUILD_JOBS
RUN --mount=type=cache,id=cogore-cargo-registry,target=/usr/local/cargo/registry \
  --mount=type=cache,id=cogore-target,target=/app/target,sharing=locked \
  CARGO_TARGET_DIR=/app/target nice -n 19 ionice -c 3 -t node tools/setup.mjs

# The full release build of the site (tools/release-build.mjs): simulator WASM, content
# packs, page images and the Astro site, then the release check.
FROM site-tools AS site-build
ARG COGORE_REVISION=
ARG COGORE_RELEASE_TARGET=prod
ARG COGORE_RELEASE_ALLOW_PARTIAL=0
# Empty: every development challenge (tools/path-content-dev.mjs). A comma list narrows it.
ARG COGORE_DEV_CHALLENGES=
ARG PUBLIC_ACCOUNTS=
# on: the challenge pages. The build checks them against the dated record
# packages/content/challenge-versions.json and stops when it is stale (docs/release.md).
ARG PUBLIC_CHALLENGES=
ARG PUBLIC_TURNSTILE_SITE_KEY=
ARG PUBLIC_SOURCE_URL=
ARG CARGO_BUILD_JOBS
ARG COGORE_NODE_MEMORY_MB=3072
COPY . .
RUN --mount=type=cache,id=cogore-pnpm-store,target=/pnpm-store \
  pnpm install --frozen-lockfile --store-dir /pnpm-store
# COGORE_CONTENT_RELEASE=1: the content packs use an optimized CLI (the same packs, about
# 20 minutes faster than the debug CLI).
RUN --mount=type=cache,id=cogore-cargo-registry,target=/usr/local/cargo/registry \
  --mount=type=cache,id=cogore-cargo-git,target=/usr/local/cargo/git \
  --mount=type=cache,id=cogore-target,target=/app/target,sharing=locked \
  set -eu; \
  find . \( -name node_modules -o -path ./target -o -path ./.git \) -prune -o -type f -exec touch {} +; \
  revision="${COGORE_REVISION:-$(git rev-parse HEAD 2>/dev/null || true)}"; \
  if [ -z "$revision" ]; then echo "No revision: build from a Git checkout or set COGORE_REVISION." >&2; exit 1; fi; \
  COGORE_GIT_SHA="$revision" CARGO_TARGET_DIR=/app/target COGORE_CONTENT_RELEASE=1 \
    NODE_OPTIONS="--max-old-space-size=${COGORE_NODE_MEMORY_MB}" \
    nice -n 19 ionice -c 3 -t node tools/release-build.mjs --target "$COGORE_RELEASE_TARGET" --work /site; \
  node tools/release-check.mjs --dist /site/dist

FROM scratch AS site
COPY --from=site-build /site/dist/ /

FROM debian:trixie-slim@sha256:a29215f6a35e51e22adffa17f89e9d2ef06214e64a2bad10d765c46aea49f11f AS runtime-base
RUN apt-get update && apt-get install --yes --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/* && useradd --system --uid 10001 cogore
COPY crates/render/fonts/licenses /usr/share/licenses/cogore-fonts

FROM scratch AS programs
COPY --from=build /out/ /

FROM runtime-base AS render-font-test
COPY --from=build-render /app/target/release/font-proof /usr/local/bin/font-proof
COPY --from=build-render /app/target/release/card-proof /usr/local/bin/card-proof
USER cogore
ENTRYPOINT ["font-proof"]
CMD ["/tmp/font-proof"]

FROM runtime-base AS app
COPY --from=programs --chmod=0755 /cogore-api /cogore-worker /usr/local/bin/
USER cogore
EXPOSE 8080 9090
CMD ["cogore-api"]

FROM app AS release
# Empty: the revision then comes from release.json (cogore-release-env).
ARG COGORE_REVISION=
# Empty: no version check against a build argument (release.json has the package.json version).
ARG COGORE_VERSION=
ARG COGORE_SOURCE_URL=
# Root owns these files, so the program user can read them but never change them. Fixed
# modes make them readable whatever the umask of the checkout.
COPY --from=site --chown=root:root . /app/web
COPY --chown=root:root --chmod=0644 packages/i18n/glossary.json /app/glossary.json
# The content source holds reference boards. It is never served as public files.
COPY --chown=root:root --chmod=0755 packages/content /app/content-source/packages/content
COPY --chown=root:root --chmod=0755 infra/compose/release-env.sh /usr/local/bin/cogore-release-env
ENV COGORE_REVISION=${COGORE_REVISION} \
  WEB_DIST_PATH=/app/web \
  CONTENT_PACK_PATH=/app/web/packs/manifest.json \
  DAILY_SOURCE_PATH=/app/content-source \
  GLOSSARY_PATH=/app/glossary.json
LABEL org.opencontainers.image.title="cogore" \
  org.opencontainers.image.description="Cogore API, worker, site files and content packs" \
  org.opencontainers.image.licenses="MIT" \
  org.opencontainers.image.version="${COGORE_VERSION}" \
  org.opencontainers.image.revision="${COGORE_REVISION}" \
  org.opencontainers.image.source="${COGORE_SOURCE_URL}"
# The site must be a release build (tools/release-build.mjs) of the same revision and
# version as the build arguments, when they are set.
RUN set -eu; \
  revision="$(sed -n 's/^ *"revision": "\([0-9a-f]\{40\}\)",\{0,1\}$/\1/p' /app/web/release.json)"; \
  test -n "$revision"; \
  if [ -n "${COGORE_REVISION}" ]; then test "$revision" = "${COGORE_REVISION}"; fi; \
  if [ -n "${COGORE_VERSION}" ]; then grep -q "\"version\": \"${COGORE_VERSION}\"" /app/web/release.json; fi; \
  test -f /app/web/packs/manifest.json
ENTRYPOINT ["cogore-release-env"]
CMD ["cogore-api"]

# The default target stays the plain program image.
FROM app AS runtime
