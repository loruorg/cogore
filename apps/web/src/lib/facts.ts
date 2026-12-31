import type { SiteCounts } from "./site-counts";

/**
 * What Cogore says about itself, in English: the questions of the home page. The first ones are
 * the key facts. /about, /pricing and llms.txt repeat them in the same words, and the README has
 * the ones with no total (facts.test.ts).
 */
export interface Fact {
  id: string;
  question: string;
  /** Plain text. A link stands as [text](/path), and code as `code`. */
  answer: string;
}

export const costAnswer =
  "Cogore is free. It has no paid plan, no trial that ends and no ads, and it never asks for a card.";

export function facts(counts: SiteCounts): readonly Fact[] {
  return [
    {
      id: "what",
      question: "What is Cogore?",
      answer: `Cogore teaches you how to train, evaluate and serve language models, and how to design the systems around them. It has ${counts.lessons} lessons, ${counts.labs} interactive labs and a system design game with ${counts.levels} levels, all in your browser.`,
    },
    { id: "cost", question: "What does it cost?", answer: costAnswer },
    {
      id: "start",
      question: "How do I start?",
      answer:
        "Open [the pretraining path](/paths/pretraining) and read the first lesson, or play [the first level](/play/signal-01). You need no account and no download.",
    },
    {
      id: "different",
      question: "What makes it different?",
      answer:
        "You test what you read. Each lab calculates its result from your inputs, and a simulator runs traffic through the systems that you design.",
    },
    {
      id: "who",
      question: "Who is it for?",
      answer: `Engineers who want to work on language models or on the systems that run them. Each of the ${counts.paths} [paths](/paths) is for one role and names the level that you start from.`,
    },
    {
      id: "lesson",
      question: "What is in a lesson?",
      answer: `A worked problem with real numbers, an exercise with its solution, a quiz and review cards. Lessons and levels are in English. The interface is in ${counts.languages} languages.`,
    },
    {
      id: "skip",
      question: "Can I skip what I know?",
      answer:
        "Yes. Each path and each course has a test. It marks the lessons that you can prove you know, and you start at the first one that is left. The review checks later that you still know the rest.",
    },
    {
      id: "game",
      question: "How does the game check my design?",
      answer:
        "A simulator in your browser calculates latency, cost and errors for your board. The same design always gives the same result, and many designs can pass a level.",
    },
    {
      id: "account",
      question: "Do I need an account?",
      answer:
        "No. Without one, your progress stays in your browser. A free account syncs it between devices. Ranks, duels and co-op rooms need an account.",
    },
    {
      id: "devices",
      question: "Does it work on a phone and offline?",
      answer:
        "Yes. It runs in the browser on phones and computers. Pages that you opened also work offline, and you can save a whole path.",
    },
    {
      id: "source",
      question: "Is it open source?",
      answer:
        "Yes, under the MIT license. You can read the code, correct a lesson or [run Cogore on your own machine](/open-source).",
    },
    {
      id: "assistants",
      question: "Can my AI assistant use it?",
      answer:
        "Yes. [Connect it to Cogore](/guides/cogore-in-your-ai-assistant), and it can search the lessons, read them and give you number drills. You can also add .md to the address of a page to get it as Markdown, for example [/lessons/kv-cache-memory.md](/lessons/kv-cache-memory.md). The main pages are in [llms.txt](/llms.txt).",
    },
  ];
}

/** How the upload of code practice works (public/code/submit.sh and submit.ps1). */
export const uploadFacts: readonly Fact[] = [
  {
    id: "upload",
    question: "What does the upload send?",
    answer:
      "The source files of the folder where you run the command, with at most 100 KB for each file and 200 KB in all. It leaves out lockfiles, build output and files that may hold a secret, such as .env. You see the list of files before it asks you to send them.",
  },
  {
    id: "upload-agent",
    question: "Can my coding agent run the upload?",
    answer:
      "Yes. Copy the command from the practice page into your agent. With no terminal, the command lists the files and sends nothing. When you agree, the agent runs it again with `--yes` at the end (Windows: `-Yes`). It can add a note for the reviewer with `--notes TEXT` (Windows: `-Notes TEXT`).",
  },
  {
    id: "upload-limit",
    question: "How many reviews do I get?",
    answer:
      "An AI model reviews your code once a day without an account and 3 times a day with a free one. The day starts at 00:00 UTC.",
  },
];

/** What it is, the price, how to start and the main difference. */
export const keyFacts = (counts: SiteCounts): readonly Fact[] => facts(counts).slice(0, 4);

export interface AnswerPart {
  text: string;
  href?: string;
  code?: true;
}
/** The texts, links and code of an answer. */
export function answerParts(answer: string): AnswerPart[] {
  return [...answer.matchAll(/\[([^\]]+)\]\(([^)]+)\)|`([^`]+)`|[^[`]+/gu)].map(
    ([all, text, href, code]): AnswerPart =>
      text && href ? { text, href } : code ? { text: code, code: true } : { text: all },
  );
}
/** The answer with no links and no marks, for structured data. */
export const answerText = (answer: string): string =>
  answerParts(answer)
    .map(({ text }) => text)
    .join("");
