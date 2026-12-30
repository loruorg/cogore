// Writes `notebooks/`: one Jupyter notebook per workshop, for Google Colab, Kaggle and Jupyter.
// `--check` fails when the notebooks are older than the workshops.
import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { readStudy } from "../packages/study/src/load.ts";

const root = new URL("..", import.meta.url).pathname;
const folder = `${root}notebooks`;
const repository = "loruorg/cogore/blob/main/notebooks";
const site = "https://cogore.com";
const colab = (id) => `https://colab.research.google.com/github/${repository}/${id}.ipynb`;
const kaggle = (id) =>
  `https://kaggle.com/kernels/welcome?src=https://github.com/${repository}/${id}.ipynb`;
const rule = `# ${"-".repeat(75)}\n`;
const divider = `${rule}# Checks. Read them, but do not change anything below this line.\n${rule}`;

const { workshops, lessons } = readStudy(`${root}packages/content/study`);
const titles = new Map(lessons.map(({ id, title }) => [id, title]));
const levels = ["warm-up", "interview", "deep"];
const ordered = [...workshops].sort(
  (a, b) => levels.indexOf(a.level) - levels.indexOf(b.level) || a.minutes - b.minutes,
);

const cell = (kind, id, text, metadata = {}) => ({
  cell_type: kind,
  id,
  metadata,
  source: text.trim().split(/(?<=\n)/u),
  ...(kind === "code" ? { execution_count: null, outputs: [] } : {}),
});
// The asyncio code of a check cannot start inside the event loop of the notebook.
const run = `from threading import Thread

checking = Thread(target=run_checks)
checking.start()
checking.join()`;
const fold = (summary, text) =>
  `<details><summary>${summary}</summary>\n\n${text.trim()}\n\n</details>`;

function notebook({ id, title, minutes, needs, brief, tasks, hints, extend, starter, lessons }) {
  // The file has a docstring, the part to write, the checks and the call.
  const [head = "", end = ""] = starter.split(divider);
  const code = head.replace(/^"""[\s\S]*?"""\n/u, "");
  const checks = end.replace(/\n+if __name__ == "__main__":\n {4}run_checks\(\)\n$/u, "");
  if (!code.includes("NotImplementedError") || !checks.includes("def run_checks()"))
    throw new Error(`${id}: starter.py has no part to write or no checks.`);
  if (checks.includes("__main__")) throw new Error(`${id}: starter.py must end with run_checks().`);
  const list = tasks.map((task, i) => `${i + 1}. **${task.title}**\n\n    ${task.ask.trim()}`);
  const cells = [
    cell(
      "markdown",
      "brief",
      `# ${title}\n\n[![Open in Colab](https://colab.research.google.com/assets/colab-badge.svg)](${colab(id)})\n\nAbout ${minutes} minutes. Needs ${["Python 3", ...needs].join(" and ")}.\n\n${brief}`,
    ),
    cell("markdown", "tasks", `## Tasks\n\n${list.join("\n\n")}`),
    cell("code", "code", code),
    cell(
      "markdown",
      "check",
      "## Check your code\n\nRun the first cell once. Run the second cell after each change of your code.",
    ),
    cell("code", "checks", `#@title The checks\n${checks}`, {
      cellView: "form",
      jupyter: { source_hidden: true },
    }),
    cell("code", "run", run),
    cell(
      "markdown",
      "hints",
      `## Hints\n\n${hints.map((hint, i) => fold(`Hint ${i + 1}`, hint)).join("\n\n")}`,
    ),
    cell(
      "markdown",
      "next",
      `## Solution and next steps\n\n[Read the solution on Cogore](${site}/workshops/${id}#solution) after your checks pass.\n\n${extend.map((idea) => `- ${idea}`).join("\n")}\n\nLessons: ${lessons.map((lesson) => `[${titles.get(lesson)}](${site}/lessons/${lesson})`).join(", ")}.`,
    ),
  ];
  const metadata = {
    colab: { name: `${id}.ipynb`, provenance: [] },
    kernelspec: { display_name: "Python 3", language: "python", name: "python3" },
    language_info: { name: "python" },
  };
  return `${JSON.stringify({ cells, metadata, nbformat: 4, nbformat_minor: 5 }, null, 1)}\n`;
}

const readme = `# Workshops as notebooks

Write one part of a language model system in Python, then run its checks. Each notebook has the tasks,
the checks and hints. The solution is on [cogore.com](${site}/workshops). You need no account on Cogore.

| Workshop | Minutes | Open |
|---|---|---|
${ordered
  .map(
    ({ id, title, minutes }) =>
      `| [${title}](${id}.ipynb) | ${minutes} | [Colab](${colab(id)}), [Kaggle](${kaggle(id)}) |`,
  )
  .join("\n")}

\`node tools/notebooks.mjs\` writes this folder from \`packages/content/study/workshops\`. Change the workshop,
then run it again. \`uv run tools/notebooks-test.py\` runs each notebook with its solution.
`;

const files = new Map([
  ["README.md", readme],
  ...ordered.map((workshop) => [`${workshop.id}.ipynb`, notebook(workshop)]),
]);
if (process.argv.includes("--check")) {
  const found = readdirSync(folder);
  const old = [...files].filter(
    ([name, text]) => !found.includes(name) || readFileSync(`${folder}/${name}`, "utf8") !== text,
  );
  const extra = found.filter((name) => !files.has(name));
  if (old.length || extra.length)
    throw new Error(`notebooks/ is old. Run: node tools/notebooks.mjs`);
} else {
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder);
  for (const [name, text] of files) writeFileSync(`${folder}/${name}`, text);
}
console.log(`${ordered.length} notebooks`);
