# Changelog

All notable changes to Cogore. The version policy is in `docs/release.md`.

## [Unreleased]

### Added

- MCP server at `https://cogore.com/mcp`: an AI assistant searches the site, reads a lesson, gets a drill with new numbers and checks an answer.
- Teach Jay to write (`/train`): trains a small language model in the browser, with a score and a link for each run.
- Keep the run alive (`/run`): 14 days on call for 1,024 simulated GPUs, with a postmortem.
- Daily estimate (`/estimate`): one question on the numbers of AI systems each day.
- Practice (`/practice`): short sessions from any lesson, module or path, and from your mistakes.
- Daily goal, points, levels, streak with freezes, quests, a chest and medals. Quiet mode turns all of it off.
- Sounds for answers, builds and wins, with a switch on each exercise.
- Goals, shareable settings, a picture and an embed for each lab. Ten labs ask for a prediction first.
- The steps of each number: a "how this is computed" list for quiz questions and estimates, links to the source, and a form for mistakes.
- System design path and lessons, and 8 hands-on lessons on evaluations, datasets and fine-tuning.
- Jay, the bird of the logo.
- Save a path for offline use.
- 69 lessons on model architecture, training data, pretraining, distributed training and interview skills, and 3 interview cases.
- Release build of the site (`pnpm build:release`) and a release check (`tools/release-check.mjs`).
- Cloudflare Workers configuration for the site, with a Worker that sends the share, embed, daily and profile pages to the API.
- Release workflow: images with SBOM and provenance, staging deploy, smoke tests, production deploy after approval.
- Encrypted Postgres backups: WAL archive, nightly dump, weekly base backup, restore drill and point-in-time restore.
- Separate Postgres roles for migrations, the application and backups.
- `GET /healthz` reports the version and the Git revision.
- `/metrics` on a private port, and alert rules.
- Worker health check.
- Runbooks: deploy, rollback, backup and restore, origin protection, incident, key rotation.

### Changed

- Paths are a trail of steps with one next step.
- The home page starts with a model that you train, then the eight stages of a model's life.
- The first visit saves 0.35 MB, not 42 MB. Main pages follow on Wi-Fi.
- Leaderboards accept each new content version at deploy.
- Each push to `main` deploys from this repository: public images in GHCR, the API on Dokploy, the site on Cloudflare Workers.
- The API and worker stop cleanly on SIGTERM. The API has request time limits and a header read time limit.
- API responses have HSTS, a strict CSP and `X-Robots-Tag: noindex`.
- The worker no longer runs migrations. Only `cogore-api migrate` changes the schema.
- Outside development, object storage settings and the CDN URL must be HTTPS and complete.
- The development Compose file is now `infra/compose/docker-compose.dev.yml`.
- The production Compose file is ready for Dokploy: no host port, journald logs, site and content in the image.
