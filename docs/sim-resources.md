# Built-in simulation data

The JSON files in `packages/content/catalog/` remain the source of truth. External content packs still use the shared typed JSON schema and its validation.

The simulator build reads those files through `cogore_content` types. It writes an internal packed file into Cargo's output directory. The runtime reconstructs the complete `PartCatalog`, `ProtocolTable`, and `NetworkDefaults` once. It preserves display metadata, ports, enum order, property bounds, edit rules, defaults, units, and all measured values. No user input uses this decoder.

The packed file uses a version tag, shared UTF-8 strings, shared property definitions, and exact little-endian f64 values. String and collection bounds are checked during the build. The decoder uses safe slice operations. A build error or a failed typed equality test stops an invalid format change. This file is internal; it is not an import, storage, or network contract.

## What the numbers assume

The part values and the price table are rounded planning values from October 2026, not a benchmark of one product. A rate counts simple operations on one vCPU at full load: one row or item by its index or key, one small message, one simple JSON request. A database write includes a commit to disk. A level can set other values for a part: `signal-01` gives Postgres 0.5 vCPU and `readsPerVcpu` 2,000, so each read takes 0.5 ms of CPU and the part answers 1,000 reads/s.

The site shows the assumption next to each number: `/numbers` has one line in each row (`numbers.assume.*`), and the limit line of a level names the vCPU and the CPU time of one operation (`assumeText` in `apps/web/src/features/play/Situation.tsx`). A new row or a changed value needs its assumption in the same change.

## Checks

Tests compare every reconstructed field with the typed source JSON. A second test checks deterministic bytes, Unicode, ordered lists with repeated and empty values, absent versus empty units, and negative-zero bits. The catalog-only candidate passed all 239 native/WASM comparisons. The catalog, protocol, and network candidate also passed all 239 comparisons.

With the prior optimizer settings, packing all three data sets reduced the core from 426,878 to 405,993 gzip bytes. A typed wave-event time change reduced it to 404,958 bytes. The wave test preserves all fields for each of the 19 event variants and leaves source events unchanged.

A later local experiment limits Binaryen inlining. It measured 363,577 gzip and 284,987 Brotli bytes, with all exports present. The same 300-part Node test measured a worker median of 0.213 ms and p95 of 0.304 ms. These results are local; they do not prove the browser or CI performance limits. The optimizer change still needs the next full paired native/WASM check before adoption. The public artifact remains fixed.

The next paired candidate uses the inlining limit and the approved removal of unused internal core exports. It passed 248 full native/WASM report and hash comparisons through `load`, `set_board`, `run`, binary step, and binary scrub. Core measured 353,734 gzip / 278,570 Brotli bytes. Brotli passes; gzip remains 3,734 bytes over its limit. Labs measured 254,749 gzip / 197,575 Brotli bytes. Public files remain unchanged. The new pair also includes the separately tested Scale02 routing and fixed Raft report timing rules.
