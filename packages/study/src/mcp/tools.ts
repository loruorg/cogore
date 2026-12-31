import { amount, type Drill, drillById, drills, gradeAnswer, readAnswer } from "../drill/index.ts";
import { type Json, type Tool, ToolError } from "./protocol.ts";

/** One page of the site: its path, its title and one sentence about it. */
export interface Page {
  path: string;
  title: string;
  line: string;
}
/** The pages of the site. The Worker reads them from the static files. */
export interface Library {
  /** The pages that a question is about, the best first. */
  search(query: string, limit: number, prefix: string): Promise<Page[]>;
  /**
   * The text of a page in Markdown. `address` can be a URL, a path or the last part of one.
   * With no such text, the page that runs only in a browser or the pages with a similar address.
   */
  read(
    address: string,
  ): Promise<{ path: string; text: string } | { live: Page } | { similar: Page[] }>;
}

const SITE = "https://cogore.com";

/** What a page is, by the start of its path. The names are for a model, so they are common words. */
const KINDS = {
  lesson: "/lessons/",
  lab: "/labs/",
  concept: "/learn/",
  course: "/courses/",
  path: "/paths/",
  level: "/l/",
  challenge: "/c/",
  comparison: "/vs/",
  calculator: "/tools/",
  interview: "/interview/",
  workshop: "/workshops/",
  code: "/code/",
  guide: "/guides/",
  article: "/blog/",
} as const;
type Kind = keyof typeof KINDS;
const kinds = Object.keys(KINDS) as Kind[];
const kindOf = (path: string): Kind | "page" =>
  kinds.find((kind) => path.startsWith(KINDS[kind])) ?? "page";

const LIMIT = 8;
const MOST = 20;

const row = ({ path, title, line }: Page): Json => ({
  title,
  kind: kindOf(path),
  url: SITE + path,
  summary: line,
});

/** The value of a text argument. A model can send a number for a text. */
function text(args: Json, name: string): string | undefined {
  const value = args[name];
  if (value === undefined || value === null) return undefined;
  const said = typeof value === "number" ? String(value) : value;
  if (typeof said !== "string" || !said.trim())
    throw new ToolError(`${name} must be a text that is not empty.`);
  return said.trim();
}
function needed(args: Json, name: string): string {
  const value = text(args, name);
  if (value === undefined) throw new ToolError(`${name} must be a text that is not empty.`);
  return value;
}

/** Links lead to the page for people. The Markdown copies link to each other. */
const forPeople = (markdown: string) =>
  markdown
    .replaceAll(`${SITE}/index.md`, `${SITE}/`)
    .replace(/(https:\/\/cogore\.com\/[^\s)#]+)\.md(?=[)#\s]|$)/g, "$1");

const drillsOf = (lesson: string) => drills.filter(({ lessons }) => lessons.includes(lesson));
const lessonUrls = (drill: Drill) => drill.lessons.map((id) => `${SITE}${KINDS.lesson}${id}`);
const drillUrl = (drill: Drill) => `${SITE}/drills?drill=${drill.id}`;

const search = (library: Library): Tool => ({
  name: "search",
  title: "Search Cogore",
  description:
    "Find lessons, interactive labs, concepts, game levels and other pages on how language models are trained and served and on system design. Returns the title, kind, address and a one-sentence summary of each page. Read a page with read_page.",
  properties: {
    query: {
      type: "string",
      description:
        'The subject in a few words, such as "KV cache memory" or "loss spikes". If a phrase finds nothing useful, try the technical name of the idea.',
    },
    kind: {
      type: "string",
      enum: kinds,
      description:
        'Only this kind of page. "concept" and "level" are about system design. Without it, all kinds.',
    },
    limit: {
      type: "integer",
      minimum: 1,
      maximum: MOST,
      description: `The most results to return. Without it, ${LIMIT}.`,
    },
  },
  required: ["query"],
  async run(args) {
    const query = needed(args, "query");
    const kind = text(args, "kind");
    if (kind !== undefined && !Object.hasOwn(KINDS, kind))
      throw new ToolError(`There is no kind "${kind}". Use one of: ${kinds.join(", ")}.`);
    const limit = args.limit ?? LIMIT;
    if (typeof limit !== "number" || !Number.isInteger(limit) || limit < 1 || limit > MOST)
      throw new ToolError(`limit must be a whole number from 1 to ${MOST}.`);
    const pages = await library.search(query, limit, kind ? KINDS[kind as Kind] : "/");
    return {
      results: pages.map(row),
      ...(pages.length
        ? {}
        : {
            next: `No page is about this. Try the technical name of the idea${kind ? ", or leave out kind" : ""}. The list of all lessons is the page /lessons.`,
          }),
    };
  },
});

const readPage = (library: Library): Tool => ({
  name: "read_page",
  title: "Read a lesson or another page",
  description:
    "The full text of a Cogore page in Markdown. A lesson has its explanation with worked numbers, an exercise with its solution, review cards and interview questions. Labs, quizzes and game levels run in a browser: the text says what they do, and the learner opens the address.",
  properties: {
    page: {
      type: "string",
      description:
        'The address from search, a path such as "/lessons/kv-cache-memory", or the id of a lesson such as "kv-cache-memory". "/lessons", "/labs", "/courses" and "/paths" are lists.',
    },
  },
  required: ["page"],
  async run(args) {
    const address = needed(args, "page");
    const found = await library.read(address);
    if ("live" in found)
      throw new ToolError(
        `${found.live.title} runs only in a browser and has no text. Send the learner to ${SITE}${found.live.path}.`,
      );
    if ("similar" in found)
      throw new ToolError(
        [
          `There is no page "${address}".`,
          ...(found.similar.length
            ? [
                "The closest ones:",
                ...found.similar.map(({ path, title }) => `- ${title}: ${SITE}${path}`),
              ]
            : ["Find the page with search."]),
        ].join("\n"),
      );
    const own = found.path.startsWith(KINDS.lesson)
      ? drillsOf(found.path.slice(KINDS.lesson.length))
      : [];
    const practice = own.length
      ? `\n## Drills on this lesson\n\nEach one draws new numbers. Call get_drill with its id.\n\n${own.map(({ id, title }) => `- ${id}: ${title}`).join("\n")}\n`
      : "";
    return forPeople(found.text) + practice;
  },
});

/** The drill and the seed of its numbers in one word, so that no state is kept between two calls. */
const questionOf = (drill: Drill, seed: number) => `${drill.id}.${seed.toString(36)}`;
function drawOf(question: string) {
  const [, id = "", code = ""] = /^([a-z0-9-]+)\.([0-9a-z]{1,7})$/.exec(question) ?? [];
  const drill = drillById(id);
  const seed = Number.parseInt(code, 36);
  if (!drill || !(seed <= 0xffff_ffff))
    throw new ToolError(
      `There is no question "${question}". Send the value of "question" from get_drill.`,
    );
  return { drill, draw: drill.generate(seed) };
}

function pickDrill(args: Json): Drill {
  const id = text(args, "drill");
  if (id !== undefined) {
    const drill = drillById(id);
    if (!drill)
      throw new ToolError(
        `There is no drill "${id}". Use one of: ${drills.map((one) => one.id).join(", ")}.`,
      );
    return drill;
  }
  const lesson = text(args, "lesson")
    ?.replace(/[?#].*$/, "")
    .replace(/(?:\.md)?\/*$/, "")
    .replace(/^.*\//, "");
  const some = lesson === undefined ? drills : drillsOf(lesson);
  const drill = some[Math.floor(Math.random() * some.length)];
  if (!drill)
    throw new ToolError(
      `The lesson "${lesson}" has no drill. Choose one with "drill", or use the exercise in the text of the lesson.`,
    );
  return drill;
}

const getDrill: Tool = {
  name: "get_drill",
  title: "Get a drill with new numbers",
  description:
    "A calculation exercise about training or serving a language model, such as the memory of a KV cache or the days of a training run. Each call draws new numbers. The answer is not in the result: show the question, wait for the learner, then call check_answer.",
  properties: {
    drill: {
      type: "string",
      enum: drills.map(({ id }) => id),
      description: "The drill. Without it and without lesson, any drill.",
    },
    lesson: {
      type: "string",
      description:
        'The id or address of a lesson, such as "kv-cache-memory", to get a drill about it. Not all lessons have one.',
    },
  },
  run(args) {
    const drill = pickDrill(args);
    const [seed = 0] = crypto.getRandomValues(new Uint32Array(1));
    const draw = drill.generate(seed);
    return {
      question: questionOf(drill, seed),
      title: drill.title,
      prompt: draw.prompt,
      given: draw.given.map(({ label, value, unit }) => ({
        label,
        value: amount(value, unit, 6),
      })),
      ...(draw.unit ? { answerUnit: draw.unit } : {}),
      accepted: `within ${amount(draw.tolerance * 100, "%")} of the exact answer`,
      lessons: lessonUrls(drill),
      url: drillUrl(drill),
      next: "Show the prompt and the given values. Do not solve it for the learner. Call check_answer with this question and their answer.",
    };
  },
};

const times = (factor: number) => `${amount(factor, "", 2)} times`;
function hintOf(value: number, answer: number): string {
  if (Math.sign(value) !== Math.sign(answer))
    return value === 0 ? "The answer is not zero." : "The sign is wrong.";
  const factor = value / answer;
  return factor > 1 ? `${times(factor)} too high.` : `${times(1 / factor)} too low.`;
}

const checkAnswer: Tool = {
  name: "check_answer",
  title: "Check the answer to a drill",
  description:
    "Says if the learner's answer to a question from get_drill is right, close (the right power of ten) or wrong, with the exact answer and the worked solution for these numbers.",
  properties: {
    question: { type: "string", description: 'The value of "question" from get_drill.' },
    answer: {
      type: "string",
      description:
        'What the learner answered, with its unit when it has one: "2.7 GB", "1.3e9", "25%", "12 days".',
    },
  },
  required: ["question", "answer"],
  run(args) {
    const { drill, draw } = drawOf(needed(args, "question"));
    const said = needed(args, "answer");
    const value = readAnswer(said, draw.unit);
    if (value === undefined)
      throw new ToolError(
        `"${said}" is not a number${draw.unit ? ` in ${draw.unit} or in a unit that converts to it` : ""}. Send one number, such as "${amount(12.5, draw.unit)}".`,
      );
    const result = gradeAnswer(value, draw);
    return {
      result,
      readAs: amount(value, draw.unit, 4),
      ...(result === "right" ? {} : { hint: hintOf(value, draw.answer) }),
      exactAnswer: amount(draw.answer, draw.unit),
      workedSolution: draw.steps,
      ...(draw.anchor ? { inYourHead: draw.anchor } : {}),
      lessons: lessonUrls(drill),
      url: drillUrl(drill),
      next:
        result === "right"
          ? "Say that it is right and give the shortest way to the number. For another one, call get_drill."
          : "On the first miss give only the hint and let the learner try again. Then explain the step that went wrong with the worked solution.",
    };
  },
};

export const tools = (library: Library): Tool[] => [
  search(library),
  readPage(library),
  getDrill,
  checkAnswer,
];
