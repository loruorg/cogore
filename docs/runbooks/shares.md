# Share service

The API needs the trusted content manifest, Postgres, Redis, and the private and public object stores. All image checks use local S3 in development. The share routes do not call a provider unless a title needs moderation and a provider is configured.

A guest sends a board and a decimal u64 seed. The server calculates the report. The request cannot set par, targets, sandbox mode, or a trusted report. A saved run needs its owner and its exact content version. Old rows with no available content version get a validation error.

Run and daily cards show the given board. Public response values contain the pass state, stars, cost, p99, part count, percentiles, and rank. Full board snapshots and reports open only for the owner, an exact-version verified pass, or a closed daily. Full run and ghost routes use this rule too. A failed run does not grant access.

The API prepares a small set of safe fallback cards in a background task. Health and auth do not wait for those cards. If a required fallback is not ready, the share request returns 503 with `Retry-After: 2`. Once the fallback is ready, the API inserts the share and its render job in one transaction. It then waits at most two seconds for the image. A later job uses the same immutable key. A provider or render failure cannot expose an unchecked title or a private design.

Local verification uses separate test databases. Run these commands with local service values for `TEST_S3_ENDPOINT`, `TEST_S3_ACCESS_KEY_ID`, and `TEST_S3_SECRET_ACCESS_KEY`:

```sh
CARGO_BUILD_JOBS=4 cargo +stable test -p cogore-worker --features integration-tests --test cleanup og_render
CARGO_BUILD_JOBS=4 cargo +stable test -p cogore-api --features storage-integration-tests --test auth_http shares_http -- --test-threads=2
CARGO_BUILD_JOBS=4 cargo +stable test -p cogore-render --lib
node tools/route-manifest-check.mjs
```

The HTTP checks use a local moderation fixture, real Postgres and Redis, and local S3. They do not use paid providers. The test feature can hold the real render slots to prove the two-second deadline; it does not change the production limit.

The first share UI stage passed 40 browser checks across Chromium desktop and mobile, Firefox, and mobile WebKit. It used real local services and the frozen Quorum simulator. The tests cover guest and account access, file/text/clipboard payload selection, PNG download, JavaScript-off pages, public embeds, both themes, focus and accessibility, and Latin/Cyrillic/CJK SVG-to-PNG comparison. The operating-system share menu is represented by a local browser API capture; its HTTP inputs are real.

A later source review added stricter SVG parsing, exact PNG URL matching, public-only direct embeds and immediate clearing of a prior account design. Seven local HTTP tests pass with these fixes. The revised browser regression now passes all48current scenarios across the four profiles, including a real iframe run from another local origin. The two fault-injection tests block service workers so Playwright can deliver the intended network errors. Open work includes square and WebP formats, full localized UI and card metric text, Trace, CJK font weight roles, and remaining full-plan share kinds. No whole-plan acceptance follows from this stage.

Request-time pages use `WEB_DIST_PATH` with the built Astro directory. Both `s/index.html` and `embed/index.html` are required. `infra/caddy/Caddyfile` shows the public route split. Static shells are build inputs, not public share documents. The local `tests/e2e/support/share-frontdoor.mjs` uses the same split on localhost4345. Set `PUBLIC_CDN_URL=http://localhost:59000/cogore-public` in that local test API. The public policy permits reads only; private object GET must return403.

The preview route accepts optional `image` as the exact immutable PNG URL from share creation. A mismatched or old URL returns404. A value longer than2,048characters returns400. It is never fetched. This prevents a later render job from pairing a new SVG with an earlier fallback PNG. The original PNG remains usable for display and download. Direct embed routes return404 for unlisted shares, including owner requests.

The normal local runner now serves the app through the front door on4342, while custom share proof uses4345. It sets `WEB_DIST_PATH` and the local CDN URL, and isolates both share spec files per browser with fresh Redis namespaces. It keeps all normal quotas.
