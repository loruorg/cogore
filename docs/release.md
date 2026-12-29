# Release

## Version policy

- Cogore uses Semantic Versioning. The version now is `0.1.0`.
- One version for the whole repository. `package.json` (root), the `[workspace.package]`
  version in `Cargo.toml`, and every package and crate manifest have the same value. The
  release workflow stops when the tag, `package.json` and `Cargo.toml` disagree.
- Before 1.0.0: a minor step (`0.2.0`) can change the API contract or the save format; a
  patch step (`0.1.1`) has fixes only.
- Each push to `main` deploys production (`docs/deploy.md`). A tag `vX.Y.Z` on
  `main` marks a version: `release.yml` checks it and stores the production image in
  GHCR. The tag needs a `## [X.Y.Z]` section in `CHANGELOG.md`.
- The API reports the version and the Git revision in `GET /healthz`
  (`{"status":"alive","version":"0.1.0","revision":"<sha>"}`) and in the metric
  `cogore_build_info`. The site has them in `/release.json` and in the footer mark.

## Deploy a change

1. Open a pull request. Check "Contributor agreement" and "Contribution checks".
   A study data change runs the [study checks](deploy.md#github). A mixed change also runs the full build and a staging check.
2. Merge to `main`. `deploy.yml` builds the release and deploys it: migrations, API,
   worker, the site and the email Worker (`docs/deploy.md`, "One push, one deploy").
3. Check that the workflow run passed. Its last step runs the smoke tests.

## Mark a version

1. Move the items under `## [Unreleased]` in `CHANGELOG.md` to a new `## [X.Y.Z] - DATE`
   section.
2. Set the new version in all manifests in one commit. Merge to `main` (this deploys).
3. Tag the merge commit: `git tag vX.Y.Z` and push the tag.
4. `release.yml` checks the tag, `package.json`, `Cargo.toml` and `CHANGELOG.md`, and
   stores the production image with SBOM and provenance in GHCR. It deploys nothing.

## What a release contains

`pnpm build:release` (`tools/release-build.mjs`) builds in `.local/release-build/<target>`,
so the development files stay unchanged:

- the simulator WASM, the content packs and the site, with the hosts of the target
  (`prod`: `cogore.com`, `api.cogore.com`, `cdn.cogore.com`; `staging`:
  `staging.cogore.com`, `staging-api.cogore.com`);
- `COGORE_PATH_CONTENT_BASE_URL=<site>/packs/`, `COGORE_RELEASE_DATE` (UTC date),
  `COGORE_GIT_SHA`;
- `release.json`: version, revision, content version, hosts, switches.

It refuses `PUBLIC_AUTH_TEST_MODE`, `COGORE_CHALLENGE_MODE=development`, a local or HTTP
host, a test Turnstile key, and `PUBLIC_ACCOUNTS=on` with no Turnstile key.

`node tools/release-check.mjs --dist <dir>` then fails on a local host URL, a source map,
the test sign-in, an unfilled header marker, host limits, and
partial content.

The image target `release` adds the site files, the glossary and the content source. The
`site` stage of `infra/compose/Dockerfile` runs `pnpm build:release` and the release check
inside Docker, with the revision from `.git`. `release-image.yml` replaces that stage with the
site files of its own job (named build context `site=<dist>`). The image build fails when
`release.json` is not from the revision and version of the build arguments, when they are
set.

## Challenge pages

The challenge pages (`/challenges`, `/c/*`) ship only with `PUBLIC_CHALLENGES=on`. Then the
release build needs two files:

- `packages/content/challenge-versions.json`: the dated record. It binds the date of the
  challenge pages (`lastModified`, also the sitemap date) to the exact content: the pack
  content version, the SHA-256 of the core pack, of each locale pack, of the UI messages of
  each locale and of `apps/web/src/lib/challenge-pages.json`, and the challenges of each
  locale. It is in Git.
- `<packs>/challenge-release.json`: the release build writes it after the content packs with
  `cogore content page-release`. The site build checks it again with the page verifier
  (`tools/challenge-release-verifier.mjs`, a build of the content tool from the same source).
  No model and no network are used.

The release build stops when the record does not match the built packs, and names the
fields that changed. So a change to the content, to the UI messages of a published locale
or to `challenge-pages.json` needs a new record in the same commit:

1. `pnpm content:dev`. The development packs have the same core and locale packs as the
   release build.
2. `node tools/release-build.mjs --date-challenges` writes the record for
   `apps/web/public/packs` (`--packs DIR` selects other packs). When the content did not
   change, the date stays. Changed content gets the date of today (UTC).
3. Check the diff of the record and commit it.

`node tools/release-build.mjs --check-challenges` (after `pnpm build` or `pnpm content:dev`)
fails when the record does not match the packs, so a pull request can find a stale record
before the deploy does.

Locales: English lists every challenge that has English text. Another locale enters the
record only when `packages/content/text/<locale>/_qa.json` has the checks of
`challenge-index` and of each of its challenges (`cogore content page-qa`). Today only
English has challenge pages.

Keep `COGORE_DEV_CHALLENGES` empty with `PUBLIC_CHALLENGES=on`. A shorter list makes other
packs, and the record does not match them.

## Partial content

The content tool writes only partial development packs today (names `dev-*` and
`dev-path-*`). A complete release pack needs the full level set, the challenge stages
and the daily reserves (`cogore content build` with no selector). Until then:

- previews and staging accept partial content (`--allow-partial-content`);
- the production image refuses it unless `allow_partial_content` is on. `deploy.yml` sets it to
  ship the partial game on purpose. This is a product decision for the maintainer.

## Database changes: expand, then contract

An older release must work on a newer schema, so a rollback needs no schema change.

1. Expand: add tables, columns with a default or nullable, and indexes
   (`CREATE INDEX CONCURRENTLY` in its own migration). Never rename or drop in the same
   release that stops using a field.
2. Release the code that writes both old and new fields, then the code that reads the new
   field.
3. Contract: drop the old field in a later release, after the rollback window (at least
   one release and 7 days).

- `cogore-api migrate` is the only program that changes the schema. It uses the owner role
  (`DATABASE_MIGRATE_URL`). The API and worker use the runtime role and only check that the
  schema is current. The worker waits up to 60 seconds for the migration, then stops.
- The migrator ignores an applied version that it does not know (a newer release), so an
  older release still starts. A changed checksum of a known migration still fails.
- `predeploy-backup` writes a dump before every migration. `docs/runbooks/rollback.md`
  tells how to use it.
- `tools/migration-check.mjs` (in `pnpm check`) refuses a change to an applied migration.

## Changelog

`CHANGELOG.md` has one section for each release, newest first, with the groups `Added`,
`Changed`, `Fixed`, `Removed` and `Security`. Each pull request with a visible change adds
one line under `## [Unreleased]`.
