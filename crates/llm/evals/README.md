# Labelled examples

Each of the 20 tasks has three synthetic examples with provisional labels. These 60 cases test the file format and task labels. They do not measure model accuracy. No provider was called to create or check these files.

The 150-item calibration gate for each task is still open. Before that gate can pass, add independent labels, representative languages and boundary cases, split development and held-out data, and measure each task against recorded model responses. Do not enable paid calibration jobs or upload reports without explicit authorization.

`cargo +stable test -p cogore-llm --test eval_cases` runs the local format check. Concept examples include fixed candidate data. The format test expands both concept tasks and checks the final keys. Feedback examples omit the topic question when no topic is supplied.

## Batch 2 file contract

Each UTF-8 JSONL line contains exactly `id`, `state`, `labels`, and `source`.

- `id`: unique, stable case ID.
- `state`: an object with the task input. It has no player or account identity.
- `labels`: one key for each expanded question. A noul label is a boolean. A choice label is an allowed key. A score label is a zero-based integer index.
- `source`: `authored`, `synthetic`, or `redacted`. Redacted player text requires that player's consent and the local personal-data filter. Chat models never receive player text. The plan permits moderation text only to Jev after that filter, through a zero-retention provider.

The current 60 synthetic cases keep provisional labels. Changing the file shape does not validate those labels or satisfy calibration. The runner must distinguish format validation from a measured provider result. The target is at least 150 cases per task and 30 positive cases per noul. All Batch 2 task files exist. Independent labels and measured calibration are still required.

`cargo +stable run -p cogore-llm --bin jev-eval -- --task <task> --dry-run --budget-usd 0.05` validates local files without a network call or a key read. It reports task/input hashes, counts, thresholds, zero cost and an explicit false calibration result. `--output PATH` creates a new local file and does not replace an existing report. A live runner is not enabled; it still requires implementation and explicit authorization. Store reports locally. Include task/model versions, input hash, split, thresholds, case counts, per-question precision and recall, and total cost. Never mark calibration passed from synthetic labels alone.
