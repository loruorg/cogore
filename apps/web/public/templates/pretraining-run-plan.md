# Run plan: <model name>

Owner:            Run ID:            Date of the decision:

## Question

- What this run must show:
- The result that makes us stop:
- Quality needed: loss of at most <nats> on <fixed evaluation set>

## Budget

| Part | GPU hours | USD |
|---|---|---|
| Trials and proxies | | |
| Main run | | |
| Evaluation | | |
| Reserve for failures | | |
| Total | | |

- Price of a GPU hour:
- Storage, data preparation and staff time:

## Model and data

| Item | Value | Why |
|---|---|---|
| Parameters | | |
| Layers, width, heads | | |
| Context | | |
| Vocabulary and tokenizer version | | |
| Training tokens | | |
| Data mixture (source, share, passes) | | |
| Largest model that serving can hold | | |

## Speed

- Measured FLOP/s of one GPU, from a pilot with checkpoints on:
- Goodput expected:
- Days = 6 x parameters x tokens / (GPUs x real FLOP/s x goodput x 86,400) =
- Calendar: start, end, and the reservation that covers it:

## Training settings

- Optimizer, peak learning rate, warmup, decay:
- Batch and gradient accumulation:
- Precision and parallel layout:
- Memory of one GPU: state, activations, reserve:

## Checkpoints

- Time of one save:
- Failures of the cluster, one every <hours>:
- Interval = sqrt(2 x save time x time between failures) =
- Last restore test (date, time it took):

## Alarms

| Signal | Healthy | Act when | Action | Who |
|---|---|---|---|---|
| Loss | | | | |
| Gradient norm before clipping | | | | |
| Time of one step | | | | |
| Retained tokens per second | | | | |
| Time since the last good checkpoint | | | | |

## Go or no go

- [ ] The pilot resumed from a checkpoint with the same loss
- [ ] The data order repeats after a restart
- [ ] The evaluation set is not in the training data
- [ ] Every alarm fired once in a test
- [ ] Two people can stop the run

Decision and reason:
