# Contribute to Cogore

## Report a mistake

On [Cogore](https://cogore.com), select the section with the error, then select "Report a mistake".
Keep the page and revision in the form. Quote the error and give the result you expected.
For a wrong number, include the inputs and units.

[Search existing reports](https://github.com/loruorg/cogore/issues?q=is%3Aissue) or
[open a bug, idea or lesson proposal](https://github.com/loruorg/cogore/issues/new/choose).
[Report security problems in private](SECURITY.md).

## Correct a lesson

1. Select "View the source" on the lesson page. The link shows the revision you read.
   Check the same file on `main` before you edit it.
2. Keep the lesson, question and card IDs. Progress and review schedules use them.
   Give a card a new ID if you change what it asks.
3. For a text fix, use the pencil on GitHub. For a calculation or code change, run the local check below.
   Save the change in your fork and open a pull request.
4. Link the page and explain how you checked the fix. Read the
   [contributor agreement](CONTRIBUTOR_LICENSE_AGREEMENT.md). If you agree, tick the box in the pull request description.

GitHub checks lesson data and runs Python examples that specify their output.
For changes to lessons or labs, the bot links to a preview in the check summary.
If you missed the agreement box, edit the pull request description. Push a new commit to run the code checks again.

## Check a change locally

Use Node 22.23.4 or later, pnpm 12.11.2 and Python 3. Install `uv` if the example lists Python packages in `needs`.
Run these commands from the repository root. Replace the last path with your file.

```sh
pnpm install --frozen-lockfile
node packages/study/src/lint.ts --code packages/content/study/lessons/pretraining/adamw.yaml
```

A lesson at `/lessons/adamw` has the ID `adamw`. Search [the lesson folders](packages/content/study/lessons)
for `adamw.yaml`. The [schema](packages/study/src/lesson/schema.ts) lists the fields.
State the assumptions behind a number and put the calculation in `check` for a numeric answer.

For a lab, start with its [model and tests](apps/web/src/features/labs).
For example, run `pnpm exec vitest run apps/web/src/features/labs/kv-pages/model.test.ts`.
To try it in a browser, follow the [build instructions](README.md#build-and-run) and open
`http://127.0.0.1:4321/labs/kv-pages`.

## Before review

- For a code change, run `pnpm run setup`, `pnpm check` and `cargo xtask check`.
- For a visible change, check both themes at 390 x 844 and 1440 x 900.
  Test the keyboard, touch and reduced motion. See [the design rules](apps/web/DESIGN.md).
- If a check fails, open "Contribution checks" for the job and local command.
  The [release guide](docs/release.md) covers changes to challenge data.

Follow the [code of conduct](CODE_OF_CONDUCT.md). Cogore ships under the [MIT license](LICENSE).
