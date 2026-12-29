# Train a language model

Open `/train` and select **Start training**. Lower validation loss wins. The target is
1.450 nats per character. At par, perplexity is about 4.3 out of 32 possible characters.
Before you start, the faint curve shows a measured run with the default settings.
Jay shows the output of the model with random weights.

## Model and text

The decoder starts with random weights. It uses the same table to read a character and to
score the next one. Each layer has causal attention with rotary positions and a gated
feed-forward network. The gate uses SiLU. The inner width is twice the model width.
RMS normalization has no learned gain. Each residual branch has scale
`1 / sqrt(2 × layers)`.

The text is `packages/study/train-text.txt`. It is a fixed copy, so a score stays comparable when
a lesson changes. It holds complete English sentences from the lessons, without duplicates and in
lower case. A lesson supplies sentences for training or for validation, never for both.
The 32 symbols are the letters, a space, a period, a comma, an apostrophe, a question mark
and a hyphen. The line break in the file separates the two sets.

Each step draws a batch of windows from the training set. The model uses the next character
as the target at each position. The reverse pass computes gradients for both uses of the
table and each projection. AdamW clips the global gradient norm at 1 before it updates the
moments. The moment factors are 0.9 and 0.99. The rate rises linearly during warmup.
Cosine decay then reduces it to one tenth of the peak.

The curve shows a moving mean of training loss. A batch loss above 8 nats or a nonfinite
result stops the run without a score. The score is the final mean cross-entropy on the first
8,192 targets in the validation set. All runs use the same targets. The context starts again
at each window boundary. Perplexity per character is the exponential of this score.

## What Jay writes

At each sample, the model gets the same prompt (`the `), temperature (0.65) and sampling
seed (37). Jay shows only the next 60 characters. The worker samples at fixed steps so
fast and slow devices see the same text. The word count includes each distinct complete
word in the samples that also occurs in the training text. It excludes the prompt,
unfinished words and words found only in the validation text. A match can occur by chance.
When you write with the finished model, Jay also counts new matches in the continuation.

## Compute budget

Each run has 270 billion floating-point operations. The budget counts matrix products.
It excludes normalization, activation functions, optimizer updates, text samples and validation.
Let D be width, L layers, T context length and B batch size.

- Parameters P = 32D + 10LD².
- Operations per step = 6BT × (P + LD(T + 1)).
- Steps = the number of complete steps that fit in the budget.

The bar compares the cost of one step with the number of steps that fit. On its logarithmic
scale, each doubling of the cost moves the split by the same distance. The figures above
the bar show the exact parameter and step counts.

The factor 6 counts a multiply and an addition in the forward pass and in each of the two
reverse products. Scores and values each use the lower triangle of the attention matrix.
The default model has 21,504 parameters. It gets 7,443 updates and reads 1,905,408 characters.

## Measured runs

All rows use seed 42, a peak rate of 0.008, 5% warmup and weight decay of 0.1.
The lowest score in the completed search is 1.433. Several settings beat par.

| Width | Layers | Heads | Context | Batch | Steps | Validation loss |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 128 | 4 | 4 | 64 | 16 | 63 | 2.211 |
| 64 | 2 | 4 | 32 | 8 | 1,993 | 1.537 |
| 32 | 2 | 2 | 32 | 8 | 7,443 | 1.485 |
| 32 | 2 | 4 | 32 | 8 | 7,443 | 1.458 |
| 32 | 3 | 4 | 32 | 8 | 5,034 | 1.443 |
| 32 | 3 | 4 | 64 | 8 | 2,313 | 1.440 |
| 32 | 3 | 4 | 32 | 16 | 2,517 | 1.433 |

Use these commands from the project root to repeat the best run.

```sh
pnpm train:build
cargo run --release --locked -p cogore-tinylm --example run -- apps/web/public/packs/train-v1/lessons.txt 32 3 4 32 16 0.008 5 0.1 42
```

The first four numbers are the binary32 bit patterns of the last training loss, gradient
norm, rate and validation loss. The fifth number is the validation loss in nats.

## Replay and checks

The worker uses the same Rust code as the native program. Each reduction uses eight fixed
lanes and a fixed addition order. The build enables SIMD128. It uses no relaxed SIMD or
fused multiply-add. The pinned math library computes exponentials, logarithms and angles.
Square root uses the IEEE 754 operation. The initial weights and training windows have
separate random streams. Text samples use a third stream. Pauses and previews cannot
change the next batch.

The 16-character link code holds the format version, eight choice indexes, the full seed
and the binary32 validation loss. A shared score is a claim. Repeat the run to check it.
The example, the par table and the replay code depend on the corpus and training rules.
Give changed rules or text a new version and keep the old assets for old links.

Run `cargo test -p cogore-tinylm` to check each group of gradients against central differences.
After `pnpm train:build`, run `pnpm train:test` for three short comparisons of the optimized
browser module with native Rust. Use `node tools/train-test.mjs --full` for complete runs.

Training and generation run on the device. The browser keeps the best score and up to five
other runs. **Clear runs** removes them. The link and the image exclude the learner's prompt.
The first completed run of the local day earns the usual lab reward.
