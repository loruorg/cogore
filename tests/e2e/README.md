# End-to-end tests

Projects: mobile Chromium, mobile WebKit, desktop Chromium, desktop Firefox. Tests must use real local API, Postgres, Redis, worker, simulator, and sync services. Use local deterministic provider servers for email and external identity or model APIs. Do not replace the feature being tested with a mock success response.

Cover success, rejection, recovery, persistence, and authorization for each feature. Check every level and challenge with the real simulator. Use browser tests for each interactive task and content progression path. Include all locales, themes, mobile layouts, keyboard control, and offline behavior.

WebGL renderer cases run on the Chromium projects only. Headless Firefox on a Linux host with no GPU (CI and the test hosts) has no WebGL, and WebKit has no WebGL in workers, so the board uses its Canvas renderer there. The shader proofs that use WebGL2 in the page also run on WebKit. The Canvas fallback cases run on every project. See `support/webgl.ts`.

Full product coverage is still pending. A passing run covers only the cases that the spec files check.

```sh
pnpm exec playwright install
pnpm test:e2e:services
pnpm test:e2e
```

Do not use test counts alone as completion evidence. Read what each test asserts.
