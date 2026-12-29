# Lazy lab module

Root approved this source split on 2026-10-03. The public WASM remains at the coordinated C-09 checkpoint until the new two-module build passes comparison tests.

`cogore-sim` has a default `labs` feature. Native API and CLI builds keep this feature. The main WASM host uses the `cogore-sim-core` workspace alias with default features off. It keeps the shared input and report types, but it does not link transaction, Raft, clock, or lab-report code. A core call with lab input returns an explicit error; it must not invent a report.

`cogore-sim-labs-wasm` enables `labs` and exports two JSON control APIs:

- `lab_json({spec, seed, events})` returns the native LabResult. Seed is a lossless decimal u64 string.
- `run_json(simInput, prices)` returns the full native lab report, timeline, postmortem, and hash. It uses the same price table as the loaded level.

The worker imports this module only for a lab call or a lab level. Normal board load, step, run, pause, and scrub must not load it. A lab report uses the same trusted par, answer, hint tier, and hash normalization as the native verifier. No shared input field is removed.

Build the core and lab WASM packages in separate Cargo commands. A joint workspace WASM build can unify Cargo features and put labs back into the core. Copy and optimize each output before the next package build. Report raw, gzip -9, and Brotli sizes for each module. The main module must pass the plan's 350 KB gzip and 280 KB Brotli limits; a separate lab file does not prove that result by itself.

Before publication, compare all current native cases against the correct module, test that ordinary worker use makes no lab request, and compare lab replay and full report values. Keep the current public files and copied native servers fixed until the coordinated replacement.

The first local candidate passed 234 native/WASM report and hash comparisons. The core file measured 1,583,989 raw bytes, 422,792 gzip bytes, and 318,957 Brotli bytes. The lab file measured 1,327,870 raw bytes, 315,031 gzip bytes, and 229,456 Brotli bytes. Both core size limits remain open. Extra function merging and flow analysis saved less than 0.2 KB gzip; outlining increased compressed size. These trials did not replace the tested optimizer settings.

A local Node test used 300 parts, 50 warm ticks, and 500 measured binary ticks. It measured a worker median of 0.642 ms and p95 of 1.374 ms; the main packet reader measured 0.039 ms and 0.087 ms. No JSON parsing or encoding was allowed during measured ticks. These local results do not prove the CI, browser renderer, or reduced-CPU performance limits.

Transaction labs can now have fixed final-state invariants. The native model checks each invariant after all transactions commit or abort. Sums use checked i64 arithmetic. The replay stores sums and counts as decimal text so a sum beyond the exact JavaScript number range is not rounded. Each failed invariant adds one `invariant_violation` anomaly and one DataMismatches unit. It fails the lab even if no dependency-cycle anomaly occurred. Player choices must keep the authored invariant list.

An absent or empty invariant list adds no replay step and no serialized field. The first 234 complete fixture records remain byte-identical after this change. Seven tests cover serial doctor and booking bypasses, SSI recovery, exact large-value cancellation, multiple failed invariants, player edits, and old empty-list encoding and hashes.

The source worker uses a Vite module glob for the optional lab chunk. Creating the worker, loading a board, and ordinary board runs do not call that loader. The first lab replay or full lab report starts one shared module import and initialization. A full lab report receives the exact `input_json` output from core plus the loaded price table. The input is not reconstructed in TypeScript.

During the coordinated transition, the worker can use the held combined module only if that module exports `lab_json`. A core-only build with no lab chunk fails with a clear missing-module error. It does not create a report or remove input fields. The next public artifact handoff must install core and labs together.

The test set now includes native full reports and replay states for serial doctor and booking invariant failures, valid SSI schedules, and exact large-value cancellation. The older 234 fixture records remain unchanged. These new cases require a new paired candidate; the earlier pair has no invariant support.

The invariant-aware local pair passed 239 native report/hash comparisons, including five new invariant cases with exact replay comparison. `packages/sim/test-worker-browser.mjs` builds an isolated Vite worker and tests Chromium and WebKit on desktop and mobile. All four profiles passed: ordinary board load/run fetched no lab chunk; concurrent replay/report calls fetched one lab JS file and one lab WASM file; both outputs matched native. The source worker is linked. Public artifacts still require the coordinated API/worker handoff.

This pair measured 426,878 gzip / 321,356 Brotli bytes for core, and 319,574 / 232,487 for labs. Core still fails both size limits. Core SHA256: `fdc8ca1a2531a6a48cb0df7b50b96ae674a0706a31a9afff1244a3c8e5cf8424`. Labs SHA256: `b0962784f7cc3b1143d5c2331515fdc3114f74a2169aada8338c34718faa96e9`.

The new source uses a typed `WasmLabSession` for lab levels. It owns the level, current board, prices and native input construction. This removes the full lab decoder from core. Native content and the lazy module keep the default `lab-codec` feature. Build the modules separately to prevent feature unification. Core rejects non-null lab data; null and omitted fields stay compatible. The worker checks the actual session capability and retains the older split route for the frozen public pair. A late lazy load cannot replace a newer board, and concurrent first lab calls share one module load.

Normal board calls with a lab override now follow native rejection. Both run and start reject the override, and the next valid call works. Core no longer exports input_json; the lazy session retains that exact native-input API. This is an internal export change, not a worker API or C-09 wire change.

The browser worker now returns `SimOutputSummary`. It contains the exact report, hash and postmortem, timeline ID lists and counts, and the actual final board frame. `timeline.completedTicks` counts completed model ticks; `timeline.frameCount` counts stored frames. There is no history array in this type. A lab has no board frame and returns `finalFrame: null`. Native full output and export remain unchanged.

New hosts build and serialize this summary before allocating a JSON string. The worker uses `run_summary` and `summary` when those exports exist. The frozen older host keeps a capability fallback: it exports its full result, then the worker builds the explicit summary. If the stored last frame is not the final tick, the fallback reads that tick through binary scrub. This older fallback preserves behavior but does not claim the new export memory bound. Historical ticks remain available through `scrubTo`.
