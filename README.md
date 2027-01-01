# Cogore

[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-loruorg-cogore-81d7f95d/badge.svg)](https://www.tensorblock.co/mcp/servers/github-loruorg-cogore-81d7f95d)

Learn to pretrain, tune, evaluate and serve language models and design the systems that run them. Use [cogore.com](https://cogore.com) in your browser without an account.

Cogore is free. It has no paid plan, no trial that ends and no ads, and it never asks for a card. You test what you read. Each lab calculates its result from your inputs, and a simulator runs traffic through the systems that you design.

![A small model trains in the browser. A bird speaks its text: noise at first, words after half a minute.](docs/images/train.gif)

At [cogore.com/train](https://cogore.com/train), you can train a decoder with 21,504 parameters on your device in about half a minute. The training code is Rust in `crates/tinylm`, compiled to WebAssembly. `docs/train.md` has the math.

Say it KOGOR, with the stress on the first O: KOG-or (`docs/name.md`).

## What is in it

- 9 learning paths and 34 courses. Take a skip test or start with the first lesson. A course counts in every path that uses it.
- 345 lessons with worked examples, tested code and a quiz. Each numeric answer shows the calculation.
- 63 labs you can share or embed. Handle failures during pretraining, follow a ring all-reduce, inspect a KV cache or see how a policy learns to trick a grader.
- [Keep the run alive](https://cogore.com/run): diagnose failures from their symptoms over 14 days on call for 1,024 simulated GPUs.
- A daily estimate, 34 number drills, spaced review, 21 coding workshops with checks, and 27 interview cases with a clock and a rubric.
- 306 board levels in 18 worlds, each checked by the simulator before it ships.

A free account syncs your progress. Lessons, cases and levels are in English, and the interface is in 11 languages.

Found a mistake? [Report it](https://github.com/loruorg/cogore/issues/new/choose). Each lesson links to its source file.

Accounts, daily boards, sharing, profiles and challenges are on at cogore.com and off in the default build (see "Release switches").

## Integrations

- [An MCP server for AI assistants](https://cogore.com/guides/cogore-in-your-ai-assistant) at `https://cogore.com/mcp`, and a plugin with a study skill ([loruorg/cogore-agent-plugin](https://github.com/loruorg/cogore-agent-plugin))
- [Python workshops in VS Code](https://cogore.com/guides/python-workshops-in-vs-code), with the checks in the Test Explorer ([loruorg/cogore-vscode](https://github.com/loruorg/cogore-vscode))
- [Notebooks for Google Colab, Kaggle and Jupyter](notebooks/README.md)
- [30 Anki decks](https://cogore.com/decks) and an add-on that updates them ([loruorg/cogore-anki](https://github.com/loruorg/cogore-anki))
- [Live labs and lesson cards in Obsidian](https://cogore.com/guides/live-labs-in-obsidian) ([loruorg/cogore-obsidian](https://github.com/loruorg/cogore-obsidian))
- [Labs and boards in WordPress and other sites](https://cogore.com/guides/embed-a-lab), with an iframe or oEmbed

They read `/workshops.json`, `/decks.json`, `/labs.json` and the files under `/study/` and `/decks/`. Add fields to these files, and never rename one. After a change of a workshop, run `node tools/notebooks.mjs`.

## Study content

The content is in `packages/content/study`: `lessons`, `courses`, `paths`, `cases` and `workshops`. The formats are in `packages/study/src`. Check a change with:

```sh
node packages/study/src/lint.ts --code
```

The check recalculates numeric answers from their formulas and compares the Python output with the expected results. It also flags answers whose length gives them away.

[Compare the two course versions](docs/study-trial.md) with the same interview prompts and a second test after seven days.

## Requirements

- Node 22.23.4 or later
- pnpm 12.11.2 (`npm install --global pnpm@12.11.2`)
- Rust through rustup. `rust-toolchain.toml` selects the pinned version and the `wasm32-unknown-unknown` target.
- Docker, only for the server services and the end-to-end tests

## Set up

```sh
pnpm install
pnpm run setup
```

`pnpm run setup` puts the pinned `wasm-opt` and `wasm-bindgen` tools into `.local/tools`. It skips tools that are already there. Use `pnpm run setup`, not `pnpm setup`: the second form is a pnpm command.

## Build and run

```sh
pnpm build
pnpm dev
```

`pnpm build` compiles the simulator to WASM, writes the development content packs, and builds the site into `apps/web/dist`. These files are not in Git, so run it once before `pnpm dev`. The development server listens at `http://127.0.0.1:4321`.

To run more than one development server on the same tree, give each server its own Vite cache, for example `COGORE_VITE_CACHE_DIR=.local/vite-cache/4322 pnpm dev --port 4322`. A relative path starts at the repository root. Without it, all servers use `apps/web/node_modules/.vite`.

The web fonts are cut by hand from `packages/ui/fonts/geist/source/`. Run `uv run packages/ui/fonts/geist/subset.py` after a font update, or when CSS asks Geist for a weight below 400 or a new OpenType feature. `--check` finds both.

The server crates (API, worker, sync) are in `crates/`. To run them locally, see `infra/compose/README.md`.

## Release switches

The default build serves static pages without API calls. Once you open a page, you can return to it offline. Set these variables at build time to enable more features.

| Variable | Effect |
|---|---|
| `PUBLIC_ACCOUNTS=on` | Sign-in, sync, sharing, daily boards and profiles. Needs the API service (`PUBLIC_API_URL`). |
| `PUBLIC_CHALLENGES=on` | The challenge index and the 41 challenge pages (`/challenges`, `/c/{id}`), in English. The dated record `packages/content/challenge-versions.json` must match the packs (`pnpm challenges:check`). |
| `PUBLIC_SOURCE_URL` | Adds a source code link to the footer and `llms.txt`. |
| `PUBLIC_TURNSTILE_SITE_KEY` | The Cloudflare Turnstile site key for sign-in. Required with `PUBLIC_ACCOUNTS=on` in a release build. |
| `PUBLIC_API_URL` | The API origin. The release build sets it from the target (`https://api.cogore.com`). |
| `COGORE_RELEASE_DATE` | The release date in the footer. Defaults to the build date. |

Never set `PUBLIC_AUTH_TEST_MODE` or `COGORE_CHALLENGE_MODE=development` for a release. `infra/cloudflare/site.env.example` lists the release build settings.

## Release

```sh
pnpm build:release            # site, packs and release.json in .local/release-build/prod/dist
node tools/release-check.mjs  # fails on local hosts, source maps, test sign-in, partial content
```

`pnpm build:release --target staging` builds for the staging hosts. The site runs on Cloudflare Workers static assets (`infra/cloudflare`). Each push to `main` starts a deployment (`.github/workflows/deploy.yml`). The workflow builds the public images. Dokploy pulls them (`infra/compose/docker-compose.dokploy.yml`) and runs the migrations, the API, the worker and the backups. The workflow then deploys the site and the email Worker to Cloudflare. Postgres and Redis are Dokploy database services. See `docs/release.md` for versions and the release steps, `docs/deploy.md` for the hosts, and `docs/runbooks/` for operations.

## Check

```sh
pnpm check
cargo xtask check
```

`pnpm check` runs the migration check, lint, the i18n and copy checks, the build, the type check, the unit tests, the license check, and the SEO and route checks. `cargo xtask check` runs `cargo fmt`, `clippy` and the Rust tests.

Release smoke tests run the built static site as a guest, with no API service:

```sh
pnpm exec playwright install chromium
pnpm build
pnpm test:smoke
```

The full end-to-end suite needs Docker and the Playwright browsers. Parts of it still describe the old interface and need updates:

```sh
pnpm exec playwright install
pnpm test:e2e:services
pnpm test:e2e
```

## Star History

<a href="https://gitdebt.com/loruorg/cogore?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/loruorg/cogore/chart.svg?theme=dark&animate=1" />
    <img alt="Cumulative GitHub stars for loruorg/cogore over time" src="https://api.gitdebt.com/api/repos/loruorg/cogore/chart.svg?theme=light&animate=1" />
  </picture>
</a>

## Contributors

<a href="https://gitdebt.com/loruorg/cogore?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/loruorg/cogore/stats/contributors.svg?theme=dark&animate=1" />
    <img alt="Everyone who has landed commits in loruorg/cogore, ranked by commit count" src="https://api.gitdebt.com/api/repos/loruorg/cogore/stats/contributors.svg?theme=light&animate=1" />
  </picture>
</a>

## License

MIT. See `LICENSE`. The Trace, Geist and Geist Mono fonts use OFL-1.1. See `docs/licenses.md` for dependency licenses.
