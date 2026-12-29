# C-09: visual stream versions 1 and 2

Status: approved by root on 2026-10-03. Implementation and performance checks are in progress.
Version 2 was approved for C-12 on 2026-10-04. Its proof is in progress. Public version-1 files remain fixed.

## Shared Rust and TypeScript types

Keep the present PulseSpawn fields. Add these fields:

- kind: PulseKind = read | write | stream | event | token.
- turn: u8. The value is a fraction of the trace length: value / 255. A separate flag says whether the pulse turns. A cache hit turns at 255, the far pad.
- dir: PulseDirection = request | response.
- flags: u8. Bit 0 = turn; bit 1 = replica copy; bit 2 = retry relaunch. Bits 3–7 are zero in version 1.
- relaunchAt: Option<f64>. Absolute simulation seconds for a Retry. This is the measured retry time, with the real backoff and jitter.
- replicaLagMs: Option<f64>. The measured lag for a replica copy.

Keep all engine time and latency values as f64. Convert to f32 only when the visual packet is written. No packed value goes back into the engine. Keep the existing outcome names and assign stable byte codes: ok=0, retry=1, error=2, dropped=3. Kind codes are read=0, write=1, stream=2, event=3, token=4. Direction codes are request=0, response=1.

`t0` is the actual simulation start time. `speed` remains inverse transport time in seconds (1000 / transport_latency_ms). It excludes queue wait. The renderer gets latency as 1000 / speed and applies T(latency). Zero transport latency uses a 0.000001 ms (1 ns) visual floor in version 2. The old version-1 build used 0.001 ms. The engine still uses the true latency for physical work.

A normal request and its response are separate marks. An error mark ends at the failed hop. A retry has a return mark and a later request mark with bit 2 set. The return mark carries relaunchAt. Replica copies have bit 1 set, measured lag, and a delayed t0. Sampling uses the existing visual-only seeded streams. It does not use a latency or routing RNG stream.

The renderer owns display time. At a speed change it changes the simulation-to-display clock map without moving marks that already started. A retry cannot start before its drawn return reaches the caller; use max(mapped relaunchAt, drawn return end). Backoff and jitter remain data. This visual ordering rule does not change any report value.

## Exact 16-byte pulse record

All multibyte values use little endian. Write bytes explicitly; do not cast a Rust struct with padding.

| Byte offset | Field | Type |
|---|---|---|
| 0 | link index | u16 |
| 2 | kind | u8 |
| 3 | outcome | u8 |
| 4 | t0 minus packet timeOrigin | f32 |
| 8 | speed | f32 |
| 12 | turn | u8 |
| 13 | size | u8 |
| 14 | direction | u8 |
| 15 | flags | u8 |

Size is a scale in units of 1/16. Value 16 means the standard shape. The renderer applies the response scale of 0.7. Do not encode pixels into the physical model.

The 16 bytes do not have room for class, tick, retry time, and replica lag. Keep these facts in typed sections in the same buffer:

- Pulse groups: 12 bytes each: class u32, first pulse u32, pulse count u32. Pulse records are grouped by class. The frame tick range covers the packet; each pulse retains its t0.
- Pulse timing: 16 bytes each: pulse index u32, timing kind u32 (0=retry relaunch, 1=replica lag), value f64. Retry values are seconds relative to timeOrigin; lag values are milliseconds. Only retries and replica copies need entries.

This keeps the required record at exactly 16 bytes without limiting the current number of traffic classes or losing retry data.

## One buffer per display frame

### C-12 latency word and version boundary

Version 2 changes only the link latency word's meaning. The magic, header, directory, section IDs, strides and byte limits stay fixed. Rust and JSON gauges use `latency_log2` and `latencyLog2`. Encode a finite, nonnegative ns value with `floor(256 * log2(1 + ns) + 0.5)`, then clamp to u16. A negative or nonfinite input is an error. Decode with `2 ** (word / 256) - 1` ns for display only. At 80 ns the word is 1623, which decodes to about 79.999648933 ns. Exact Path times use Ps; the gauge cannot preserve every picosecond near zero.

The new WASM capability `display_version()` returns 2. An absent capability selects the tested frozen version-1 adapter. Other explicit versions are rejected. The worker checks packet versions against the host capability before it takes a transfer buffer. The validated `FrameView.version` selects the decoder; the value itself never selects a unit. Unknown versions fail before any display callback.

The new worker checks both full and summary JSON output. A version-1 host must use `latencyMsTenths`; a version-2 host must use `latencyLog2`. Missing, mixed, wrong-type and out-of-range words are rejected. Old gauges convert to the new FrameSnapshot shape with only their old precision. The local 4-Hz GaugeFrameMessage remains a legacy tenths-of-ms format: v1 words copy exactly, while v2 words decode and truncate/clamp to that unit. Use onFrame, scrubTo or finalFrame for ns display.

Private replay envelopes use version 3 for raw scalars and version 4 for compact scalars. Older versions 1 and 2 reject before state mutation. Their saved archives and proof files are not migrated. This display change keeps physical reports and hashes; it does not authorize a physics version change or a public module switch.

### Layout

Use a fixed 64-byte header, then a 16-byte section directory, then aligned sections. Header fields: magic u32, version u16, header bytes u16, total bytes u32, run epoch u32, sequence u32, layout revision u32, first tick u32, last tick u32, timeOrigin f64, simulation time f64, monthly cost f64, flags u32, section count u16, reserved u16. A directory entry has section kind u16, stride u16, count u32, byte offset u32, byte length u32.

Section kinds:

1. Parts: 8 bytes each (cpu u8, ram u8, disk u8, err u8, queue u16, state u8, flags u8).
2. Links: 8 bytes each (util u8, flags u8, latency word u16, queue u16, reserved u16). Version 1 uses tenths of ms; version 2 uses the C-12 log word below. Link flag 0 is cut.
3. Classes: 40 bytes each (rate, served rate, error rate, p50 ms, p99 ms: five f64 values).
4. Targets: 16 bytes each (measured f64, first failed tick u32 or 0xffffffff, pass u8, three zero bytes). Metric, class, min, and max come from the loaded level in the same order.
5. Correctness: the present nine f64 counters in Rust field order. Versions 1 and 2 use this same order.
6. Pulse groups: records above.
7. Pulses: 16-byte records above.
8. Pulse timing: records above.
9. Density: 16 bytes each (link u16, kind u8, outcome u8, class u32, rate f32, density u8, dir u8, flags u8, reserved u8).

Every section starts on an 8-byte boundary. Reject invalid versions, lengths, offsets, non-finite numbers, unknown enum codes, unknown or duplicate sections, nonzero reserved bits, and indices outside the announced layout. The total byte count is the used prefix of a recycled 1 MiB buffer; bytes after that prefix have no meaning. Validate this count and every section before creating count-dependent views. Empty sections are valid. No strings occur in a live frame.

Send one `layout` control message after start or a board/checkpoint layout change: run epoch, layout revision, ordered part IDs, link IDs, class IDs, and target metadata. This uses structured clone once per layout. It is not a tick message and does not use JSON. Keep stable timeline indices. Retired IDs may stay in the table; new IDs append. A mismatched or stale packet is discarded.

The worker frame envelope is `{type: 'frame', buffer: ArrayBuffer, paused?: boolean}`. The optional paused flag was approved by root on 2026-10-03. The flag belongs to this frame. The client delivers its final text gauge, then the paused control, in one callback after all borrowed readers finish. It must not enable paused controls before that final gauge. A discrete step or pause bypasses the 4 Hz text cadence; live text keeps that cadence. The temporary public GaugeFrameMessage remains the classic local text message.

`await api.pause()` completes only after the main thread has sent the final gauge and paused callbacks and returned that frame's buffer. The worker checks both epoch and sequence. An earlier or stale buffer return cannot complete this promise. If all three buffers are in use, pause waits for a free buffer, sends the final frame, and then waits for its return. A new load, board, run, start, or step cancels a pending pause with an error. Dispose also rejects pending and later pauses. Pause on an unstarted run completes without a binary frame. There is no timeout that treats an unfinished pause as complete.

The packet reader returns DataView/typed-array views. The renderer reads these views directly. Full reports and `run()` keep their JSON interface. Keep load/setBoard/run/start/pause/step/inject/scrubTo names. Scrub writes the same binary frame, and the worker may build its returned FrameSnapshot without JSON.

WASM holds a preallocated packet area and exposes pointer, length, and `step_binary(count)`. It aggregates visual events from every stepped tick. The worker copies this area once into a recycled transferable ArrayBuffer. Never transfer WASM memory. Use three fixed buffers for the full worker lifetime. A reset does not replace borrowed buffers. Keep the old epoch and sequence loan until its reader returns it; a known old loan frees storage for the current epoch. Reject unknown, changed, and duplicate return identities. This storage return does not make an old frame valid for display. The main thread returns a buffer only after all frame readers finish; render code copies required marks into its own ring first. No return means no new allocation: retain the latest measured window and set the overflow flag when marks are omitted.

A display scheduler batches ticks by elapsed time and the level's tick duration. It sends at most one frame every 16.667 ms, including at 16x. Cap a packet at 4,096 marks. Omitted marks set the overflow flag. They do not add to measured density. Bound delayed visual events too. A hidden page stops live display work. An explicit step returns one frame and remains paused.

## Implementation order and proof

1. Move emit_visual to visual.rs without changing reports or existing streams. Store the native hashes before this move.
2. Add the types and fixed byte codes. Export Rust/TS schemas and byte fixtures.
3. Add cache, retry, error, and replica observations from the actual path state. Test a 0.8-hit cache, a retry storm with/without jitter, and an explicit async-replica path. Test unchanged report hashes with visual mode on/off and different visual budgets.
4. Add packet writing/reading and the binary worker path. Test every byte offset, round trips, long simulation times, malformed packets, layout changes, pause, step, scrub, and buffer reuse.
5. Add worker/main performance tests at 300 parts; require no JSON.parse/stringify during ticks, at most 60 frame messages/s, worker packing <=1 ms, main handling <=0.5 ms on the CI proxy. Root adds the one-draw and reduced-motion renderer tests.
6. Split labs into a lazy WASM module and inspect code size. Keep the 350 KB gzip / 280 KB Brotli gate open until the real build passes.

Known model boundary: grouped replicas have no separate board link today. Do not draw a copy on an unrelated link. Emit copies on real replica paths; show grouped lag in gauges until explicit placement/path data exists. This remains an engine gap, not a passed replica-motion claim.

## Current client API

`createSimulator().onFrame((view, layout) => { ... })` gives validated DataView sections. Readers can return a Promise. Views stay valid until every reader finishes. Copy marks into the renderer ring before return. The client then transfers the buffer back. A return includes its original run epoch and packet sequence. A known old loan returns storage after a reset; unknown or duplicate returns cannot add storage. The client still rejects old display data. `onLayout(listener)` gives ordered IDs once per run.

`onMessage(listener)` keeps the old GaugeFrameMessage at 4 Hz for current app controls. Its pulse and density arrays are empty; visual consumers must use onFrame. Full reports keep their old message. Scrub uses the binary packet but returns a FrameSnapshot for the existing UI. The client sends page visibility to the worker; hidden time does not advance the display scheduler.

The first packet implementation and its tests are complete. Detailed physical visual observations and performance gates remain open. The public binary WASM passed 234 native report/hash comparisons and is 466,165 gzip bytes, over the size limit. Its SHA256 is 70719cbe51621e3ae79fb566b258295c37a86c89c693ccc25fb951d1ddfa13ec. New visual observation source remains separate from that tested public checkpoint until the next coordinated comparison.

Native source now has three stored visual-board goldens and five visual laws. They check measured cache turns, retry waves and jitter, real replica paths, and unchanged physical hashes across display settings. The maximum 4,096-mark packet for 300 parts and 900 links has no write allocation. The service and queue retry observation hooks remain open.

## Measured density windows

Root approved these semantics on 2026-10-03. Packet version, byte offsets, and the 16-byte density record stay unchanged. Physical reports and their hashes stay unchanged.

`rate` is offered operation attempts per simulated second on the actual link. Use the label **attempts/s**. It includes first attempts, real retries, and background work which the model routes through that link. It is not completed requests, sampled marks, bytes, or tokens. Stream, Event, and Token kinds keep the same attempts/s unit.

Each record has one `(link, class, kind)` key. Request protocols split measured read and write rates. Other protocols have one kind per class. Zero rates are included. Sum the records for a link to get its offered attempt rate, with only f32 packet rounding. Do not add pulse counts. Direction is Request and flags are zero. `outcome` is the final link status in the window: Dropped for a cut, Error for an unavailable target, or Ok. It is not a count split by success. The 0–255 density value is display intensity, not a rate unit.

A nonzero binary step batch sums `rate * tickSeconds` in f64 over all completed ticks, including idle ticks, and divides by their total simulated duration. It does not take the maximum. The first tick, last tick, and simulation time identify this measurement window. A zero-step pause repeats the last completed window without adding time or counts. With no prior display window, a full run uses its last completed tick. A new run with no completed tick sends zero rates and simulation time zero. Hidden wall-clock time never enters the mean.

Each Survive checkpoint ends the prior display window. A packet contains only the latest board state's completed ticks and keys; its first tick identifies that state window. Omitted earlier marks set overflow. This applies even when a protocol changes under the same link ID or the stable layout contains links from several boards. With no completed tick in the new state, use a zero window. Pause at the boundary repeats the last completed state until the next tick applies the checkpoint.

Scrub replays the requested tick to obtain its exact measured rates. It does not keep a full rate history. Scrub does not replace the current live window. Repeated pause or scrub packets are snapshots, not added counts. When all three buffers are borrowed, the next available buffer can carry only the latest complete window. Its header must describe that window. Never infer counts for skipped windows.

Pulse sampling and pulse overflow do not affect rates. No synthetic `1 / dt` rate is made from an omitted mark. One current board has at most 1,500 links, four classes, and two kinds per link/class: 12,000 records. Writer and reader reject more than 16,384 records before count-based work. State and packet storage are reserved before ticks; no per-mark object or fourth transfer buffer is used.

The held public WASM has the prior density semantics. Accurate attempts/s labels require the next coordinated module and server checkpoint. Native rate, batch, scrub, allocation, and native/WASM checks must pass before that switch.

The separate density candidate now passes 254 native/WASM report and hash comparisons, six native rate fixtures, and four worker browser profiles. Tests include actual attempts/s with zero mark budget and final pause delivery. The three stored physical hashes and pulse counts are unchanged. The 12,000-record packet and live host batches have zero allocation after start. This is a local candidate, not a public artifact switch.

The local 300-part Node probe measured worker median 0.206 ms and reader median 0.009 ms. Exact rate scrub at tick 299 measured 61.12 ms, compared with 61.10 ms before this change; the latest tick measured 0.034 ms. Historical scrub still replays physical work. Full browser and CI performance acceptance remains open. The candidate core is 354,496 gzip bytes and 279,211 Brotli bytes, so the gzip size gate remains open.

Root selected the matching density checkpoint after all hashes passed and DB019/020migrated. The copied public core now has SHA256 `51c62d94c38f7e28019ea64810ff4c9f9b8039f18f76961bb53374da05ba6b0b`; the lab module has `29615c80d7f3236a7dbab04c66571087e6613f00c4eacba716f3bf30607c15e2`. The renderer source now reads offered attempts/s from density records, sums classes and kinds, and replaces each window, including zero windows. It does not add counts on repeated pause packets or infer a rate from sampled pulses. Unit proof passes. The updated labels passed the next 20-case traffic/governor browser run across all four profiles.

### Native mark budget windows

The native visual budget is charged to the emission tick window (`pulse.tick * tickSeconds`). It is not charged to a later `t0` display-start bucket. A response or replica copy keeps its true delayed `t0`, so marks from different emission windows can begin in one later display window. The source test checks both the emission limit and delayed response starts, and bounds pending future marks. Existing packet record limits, three-buffer ownership, and display message limits remain in force.
