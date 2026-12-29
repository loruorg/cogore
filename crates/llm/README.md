# Provider clients

The chat client requests strict JSON and checks the result with the local schema. It asks OpenRouter to disable provider data collection. Other compatible hosts receive the plain OpenAI request fields. It rejects refusal, incomplete output, unknown properties, and external schema references. Build input from task data. Do not pass player identity or another player's text.

The Jev client uses typed noul, choice, and score questions. It checks keys, types, ranges, probability maps, and score legends. Missing confidence selects review. Both Decisions and System One endpoint paths use the same request body.

Each provider attempt gets a durable cost reservation. Four attempts are the maximum. Retries honor Retry-After and use bounded exponential delays with jitter. A transient in-flight-budget 402 can retry. Other 402 responses stop. Response bodies and keys never enter error text or logs.

Run `CARGO_BUILD_JOBS=4 cargo +stable test -p cogore-llm --features integration-tests -- --test-threads=1`. This needs real local PostgreSQL and Redis. Set TEST_DATABASE_URL and TEST_REDIS_URL to change the local defaults used by the other integration suites. Each test creates its own database and Redis namespace. Provider requests go only to a local HTTP fixture. The suite fails when the database or Redis is absent.

Live model evaluations, the 150 labelled items for each task, and the weekly paid calibration job remain required work. One small paid gateway smoke test passed on 2026-10-03. It does not satisfy the calibration gate.

Usage cost is optional. When token counts exist, the ledger uses the configured input/output rates; Jev output is free. Missing usage uses the reserved maximum. `JEV_MODEL=jev-latest` is the local Jev server alias. Absent noul criteria are omitted from the request JSON.

Jev credentials are separate from chat credentials. Set `JEV_API_KEY` for Jev. Only the exact `openrouter.ai` host can use `OPENROUTER_API_KEY` as a fallback. A foreign Jev URL without its own key sends no Authorization header. Jev can run when chat is not configured. A bare Jev origin uses `/v1/systemone`; `/api/alpha` uses `/api/alpha/decisions`. A complete endpoint path stays unchanged. Private HTTP requires an exact entry in `LLM_ALLOW_HTTP_HOSTS`; loopback is allowed for local tests. Redirects are disabled.

The chat schema adapter requires every provider object field, uses nullable values for optional fields, removes format and default annotations, and closes fixed objects. Variable maps use arrays of key/value entries only in provider data. Duplicate keys fail. The client restores maps and omitted defaults, then checks the original local schema before decoding the typed result. Local candidate generation and all ten translation paths pass this format. The adapted-schema live smoke has not run; live calls remain stopped.

`jev::expand` accepts trusted concept catalog data. It builds up to 20 level concept questions with a key-to-ID map. Failed-run expansion accepts 1–3 level concepts and at most 5 prerequisites, plus other. Colliding normalized keys fail. The HTTP client refuses either unexpanded template before it reserves cost or sends a request.
