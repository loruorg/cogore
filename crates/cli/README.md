# Content commands

Use `cargo +stable run -p cogore-cli -- --help` from the project root for command work. The root `pnpm content:translate` script runs `content translate`.

## Translation

`content translate [LEVEL|WORLD] --locale fr` uses the translate model and the shared `translation_qa` task. A command without a selector checks the English source files that exist. The explicit `all` selector still requires all 314 campaign levels. `--locale all` selects all ten non-English locales. A comma-separated selector can name more than one world or level.

The command needs explicit `APP_ENV`, `DATABASE_URL`, `REDIS_URL`, the configured translate model, and the configured QA provider. It uses the common provider configuration and durable cost ledger. Do not put credentials in source files or command output. A daily budget stop or hard HTTP 402 stops the command. Local tests use HTTP fixture servers and separate databases.

The command sends at most 20 texts in a batch. It sends only the English text, stable level IDs, locale, glossary, and prior QA failures. It keeps text keys, hint count, placeholders, part names, numbers, and units. Shared content checks enforce character limits. The current QA task checks meaning, terms, placeholders, fluency, additions, and voice. The task file owns the thresholds.

A failed text gets one singleton second generation. The private store at `.local/content-translation-attempts/v1/` locks the command and saves each attempt before dispatch. An interrupted request keeps its used attempt. Review rows keep their existing count across commands; an exhausted row does not cause a new request. Source or policy changes stop with a version error and do not reset attempts. See [Local translation attempts](../../docs/content-translation-attempts.md) for the exact crash and publication order.

Review is written to `packages/content/text/<locale>/_review.json`; the previous text stays in place. Accepted text is written to its locale path. `_qa.json` records the level ID, locale, source hash, text hash, task hash, glossary hash, and QA decisions. Accepted text and its proof are saved before the next paid call. A current passing proof skips the text. A saved candidate can resume its unused QA call without generation.

A non-English locale pack requires a current passing proof for each included text. A changed source, translation, glossary, or QA task invalidates that proof. Local `lint` and native `validate` can check unreviewed drafts, but do not claim translation QA. An English pack does not need translation QA.

The Signal batch has 13 texts with real passing QA and 127 exhausted reviews. Its remaining locale work is incomplete. Local provider tests do not certify language quality or authorize more paid calls.

## Local acceptance tests

These tests require local PostgreSQL at port 55432 and Redis at port 56379, or explicit `TEST_DATABASE_URL` and `TEST_REDIS_URL`. Each test uses a separate database and Redis namespace. The command test clears its process environment and supplies only local fixture configuration.

```sh
CARGO_BUILD_JOBS=4 cargo +stable test -p cogore-llm --features integration-tests --lib --test content_translation
CARGO_BUILD_JOBS=4 cargo +stable test -p cogore-cli --test translation --test selectors
CARGO_BUILD_JOBS=4 cargo +stable test -p cogore-cli --features integration-tests --lib --test translation_command --test translation_resume
```
