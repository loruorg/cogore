// Writes the quiz questions as a Hugging Face dataset: `node tools/questions-dataset.mjs FOLDER`.
import { mkdirSync, writeFileSync } from "node:fs";
import { readStudy } from "../packages/study/src/load.ts";

const [folder] = process.argv.slice(2);
if (!folder) throw new Error("Give the folder for the dataset.");
const site = "https://cogore.com";
const { lessons, tracks } = readStudy(
  new URL("../packages/content/study", import.meta.url).pathname,
);
const titles = new Map(tracks.map(({ id, title }) => [id, title]));
const kinds = { choice: [], number: [], multi: [], order: [] };
for (const lesson of lessons)
  for (const question of lesson.questions) {
    const row = {
      id: `${lesson.id}/${question.id}`,
      topic: titles.get(lesson.track) ?? lesson.track,
      lesson: lesson.title,
      depth: lesson.depth,
      difficulty: question.difficulty,
      question: question.prompt,
    };
    const end = { explanation: question.why, url: `${site}/lessons/${lesson.id}` };
    if (question.kind === "choice")
      kinds.choice.push({ ...row, choices: question.choices, answer: question.answer, ...end });
    else if (question.kind === "multi")
      kinds.multi.push({ ...row, choices: question.choices, answers: question.answers, ...end });
    else if (question.kind === "order") kinds.order.push({ ...row, steps: question.items, ...end });
    else
      kinds.number.push({
        ...row,
        answer: question.answer,
        unit: question.unit ?? "",
        tolerance: question.tolerance,
        calculation: question.check,
        ...end,
      });
  }
const rows = Object.values(kinds).flat();
const card = `---
license: mit
language: [en]
pretty_name: Cogore AI and systems engineering questions
size_categories: [1K<n<10K]
task_categories: [multiple-choice, question-answering]
tags: [machine-learning, llm, distributed-training, inference, system-design, education]
configs:
${Object.keys(kinds)
  .map(
    (kind) =>
      `  - config_name: ${kind}\n    data_files: ${kind}.jsonl${kind === "choice" ? "\n    default: true" : ""}`,
  )
  .join("\n")}
---

# AI and systems engineering questions

${rows.length.toLocaleString("en")} questions on how language models are trained and served and on the systems that run them: data,
architecture, optimization, distributed training, GPUs, inference, evaluation, RL and system design. Each one has an
explanation and a link to its lesson on [Cogore](${site}), a free, open source study system.

| Config | Questions | Answer |
|---|---|---|
| \`choice\` | ${kinds.choice.length.toLocaleString("en")} | \`answer\`: the index of the one right choice |
| \`number\` | ${kinds.number.length.toLocaleString("en")} | \`answer\` with its \`unit\`, a relative \`tolerance\` and the \`calculation\` |
| \`multi\` | ${kinds.multi.length} | \`answers\`: the indexes of all right choices |
| \`order\` | ${kinds.order.length} | \`steps\` in the right order. Shuffle them before you ask. |

\`\`\`python
from datasets import load_dataset

questions = load_dataset("cogore/ai-engineering-questions", "choice", split="train")
\`\`\`

The questions come from the [lessons in the repository](https://github.com/loruorg/cogore/tree/main/packages/content/study/lessons).
To report a mistake, open an [issue](https://github.com/loruorg/cogore/issues). The questions are for study. Nobody has
measured yet how well they compare models.
`;
mkdirSync(folder, { recursive: true });
writeFileSync(`${folder}/README.md`, card);
for (const [kind, items] of Object.entries(kinds))
  writeFileSync(
    `${folder}/${kind}.jsonl`,
    `${items.map((item) => JSON.stringify(item)).join("\n")}\n`,
  );
console.log(`${rows.length} questions`);
