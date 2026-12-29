# Visual stream goldens

These three boards use seed 771 and fixed 100 ms ticks. The test makes a full run, stores the physical hash and visual counts, and stores a BLAKE3 hash of the complete visual stream. It then checks the same physical hash with visuals off and with a lower visual budget.

- `cache-80`: a uniform 10,000-key workload, capacity for 8,000 entries, and a long TTL. The measured hit ratio is within one percentage point of 0.8. The sample turn ratio must be within eight percentage points of that measured value. Hits turn only on the cache link; the store link has no cache turns.
- `retry-wave`: three sources send one burst to a failed callee. Their fixed 500 ms backoff gives aligned relaunches. A separate test changes one link to jitter and requires at least three measured relaunch times.
- `async-replica`: writes use a real primary-to-replica link. Copies carry positive measured lag and a delayed start. Removing that link leaves the grouped replication state but removes every replica mark.

`goldens.json` records kinds, outcomes, directions, turn/replica/relaunch flags, density count, stream hash, and physical hash. `COGORE_UPDATE_VISUAL_GOLDENS=1` writes a new candidate. Review the physical and visual changes before accepting it. A physical-law change still needs the simulator version process; this test does not waive that rule.

These are three stored visual-board goldens. They do not replace the plan's 200 stored simulation hash cases or the native/WASM platform matrix. Service and queue retry observation hooks, the 300-part timing limits, and the renderer's motion proof remain separate work.
