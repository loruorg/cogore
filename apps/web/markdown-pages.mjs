import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { parse } from "ultrahtml";
import { copyPath } from "../../infra/cloudflare/pages.mjs";
import { pageIndex, textIndex } from "../../infra/cloudflare/similar.mjs";

/**
 * Markdown copies of the built pages for assistants and coding agents: the content of <main>
 * without navigation, controls and styling. /lessons/kv-cache-memory has its copy at
 * /lessons/kv-cache-memory.md, and the home page at /index.md. The site Worker
 * (infra/cloudflare/worker.mjs) also sends the copy to a client that asks for Markdown.
 *
 * A live part of a page says nothing without its script. `data-no-copy` leaves it out.
 * The build fails when a page that search engines may list has no copy or one that is too long.
 */
const SITE = "https://cogore.com";
/** Longer pages do not fit in one read of many assistants. */
export const LIMIT = 50_000;

const NAMED = {
  amp: "&",
  lt: "<",
  gt: ">",
  quot: '"',
  apos: "'",
  nbsp: " ",
  middot: "·",
  times: "×",
  hellip: "…",
  minus: "−",
  rarr: "→",
};
const decode = (text) =>
  text.replace(/&(?:#(\d+)|#x([\da-f]+)|(\w+));/gi, (all, decimal, hex, name) =>
    name
      ? (NAMED[name] ?? all)
      : String.fromCodePoint(Number.parseInt(decimal ?? hex, hex ? 16 : 10)),
  );

const DROPPED = new Set(
  "script style svg template button input select textarea label nav noscript canvas video audio form wbr".split(
    " ",
  ),
);
const BLOCKS = new Set(
  "address article aside blockquote details dialog div dl figure footer h1 h2 h3 h4 h5 h6 header hr li main ol p pre section table ul astro-island".split(
    " ",
  ),
);

const isText = (node) => node.type === 2;
const isElement = (node) => node.type === 1;
const attribute = (node, name) =>
  node.attributes && Object.hasOwn(node.attributes, name)
    ? decode(node.attributes[name])
    : undefined;
const hasClass = (node, name) =>
  isElement(node) && (attribute(node, "class") ?? "").split(/\s+/).includes(name);
const dropped = (node) =>
  !isText(node) &&
  (!isElement(node) ||
    DROPPED.has(node.name) ||
    attribute(node, "hidden") !== undefined ||
    attribute(node, "data-no-copy") !== undefined ||
    attribute(node, "aria-hidden") === "true" ||
    hasClass(node, "sr-only"));
const visible = (node) => (node.children ?? []).filter((child) => !dropped(child));
/** The gap of a card that asks for a missing word (features/study/lesson/LessonPage.astro). */
const isGap = (node) => hasClass(node, "study-gap");
const squash = (text) => text.replace(/\s+/g, " ");

function find(node, test) {
  for (const child of node.children ?? []) {
    if (isElement(child) && test(child)) return child;
    const inner = find(child, test);
    if (inner) return inner;
  }
  return undefined;
}

/** The text of a node, with a space between elements that stand apart only by their styling. */
function join(nodes, read) {
  let text = "";
  let afterElement = false;
  for (const node of nodes) {
    const part = read(node);
    if (!part) continue;
    const apart =
      afterElement && isElement(node) && !/\s$/.test(text) && !/^[\s.,;:!?)\]%]/.test(part);
    text += (apart ? " " : "") + part;
    afterElement = isElement(node);
  }
  return text;
}
const plain = (node) =>
  isText(node)
    ? decode(node.value)
    : node.name === "math"
      ? mathText(node)
      : isGap(node)
        ? "___"
        : join(visible(node), plain);
const words = (node) => (node ? squash(plain(node)).trim() : "");

const SPACED = /^[+−=×÷±·⋅≈≠<>≤≥≪≫∼~∝→⇒⇔∈∉⊂⊙⊕⊗←↦∣∧∨]$/u;
const group = (text) =>
  /^(?:[\p{L}\p{N}.,′∞*]*|[)\]}|])$/u.test(text) || /^\([^()]*\)$/.test(text) ? text : `(${text})`;

/** MathML as one line: `B = (λNa) / (1 − λNb)`. */
export function mathText(node) {
  const row = (nodes) => {
    let text = "";
    // A word ("log", "mod") and a variable with an index stand apart from the next letter.
    let apart = false;
    for (const [index, child] of nodes.entries()) {
      let part = mathText(child);
      if (!part) continue;
      const name = ["mi", "mtext", "mo"].includes(child.name) && /^\p{L}{2,}$/u.test(part);
      if (
        child.name === "mo" &&
        SPACED.test(part) &&
        attribute(child, "form") !== "prefix" &&
        index
      )
        part = ` ${part} `;
      else if (child.name === "mo" && part === ",") part = ", ";
      else if ((name || apart) && /[\p{L}\p{N})]$/u.test(text) && /^[\p{L}\p{N}]/u.test(part))
        part = ` ${part}`;
      if (part.trim())
        apart = name || /^m(?:sub|sup|subsup|under|over|underover)$/.test(child.name);
      text += part;
    }
    return text;
  };
  // KaTeX puts an invisible sign between a function and its argument.
  if (isText(node)) return squash(decode(node.value).replace(/[\u2061-\u2064\u200b]/g, "")).trim();
  if (!isElement(node)) return "";
  const parts = (node.children ?? []).filter(
    (child) => isElement(child) || decode(child.value ?? "").trim(),
  );
  const at = (index) => (parts[index] ? squash(mathText(parts[index])).trim() : "");
  switch (node.name) {
    case "math":
      return squash(row(parts)).trim();
    case "mtext":
      return squash(decode(parts.map((child) => child.value ?? "").join("")));
    case "mspace":
      return /^0*\.?[0-2]?\d*em$/.test(attribute(node, "width") ?? "") ? "" : " ";
    case "mfrac":
      return `${group(at(0))} / ${group(at(1))}`;
    case "msup":
    case "mover": {
      const [base, top] = [at(0), at(1)];
      if (/^[ˉ¯‾―]$/u.test(top)) return `mean(${base})`;
      if (/^[\^ˆ]$/u.test(top)) return `${base}\u0302`;
      if (/^[~˜∼]$/u.test(top)) return `${base}\u0303`;
      if (/^[⏞→]$/u.test(top)) return base;
      return /^[′*⊤†]+$/u.test(top) ? base + top : `${group(base)}^${group(top)}`;
    }
    case "msub":
    case "munder":
      return at(1) === "⏟" ? at(0) : `${at(0)}_${group(at(1))}`;
    case "msubsup":
    case "munderover":
      return at(0) + (at(1) && `_${group(at(1))}`) + (at(2) && `^${group(at(2))}`);
    case "msqrt":
      return `sqrt(${row(parts).trim()})`;
    case "mroot":
      return `${group(at(0))}^(1/${at(1)})`;
    case "mtable":
      return parts.map((child) => mathText(child).trim()).join("; ");
    case "mtr":
      return parts.map((child) => mathText(child).trim()).join(" ");
    default:
      return row(parts);
  }
}

/** Links go to the Markdown copy when the page has one. */
function address(href, context) {
  let url;
  try {
    url = new URL(href, SITE + context.page);
  } catch {
    return undefined;
  }
  if (url.origin !== SITE) return url.href;
  if (url.pathname === context.page && url.hash) return undefined;
  // A query opens one part of a live page. The copy has no such state.
  if (url.search || !context.copies.has(url.pathname)) return url.href;
  return SITE + copyPath(url.pathname) + url.hash;
}

function inline(node, context) {
  if (isText(node)) return squash(decode(node.value));
  if (dropped(node)) return "";
  if (node.name === "br") return "\n";
  if (isGap(node)) return "___";
  if (node.name === "math") {
    const text = mathText(node);
    // Markdown reads two "_" or "*" as emphasis.
    return /[_*^\\]/.test(text) ? `\`${text}\`` : text;
  }
  if (node.name === "img") {
    const alt = attribute(node, "alt");
    return alt ? `![${alt}](${address(attribute(node, "src") ?? "", context)})` : "";
  }
  const inner = join(node.children ?? [], (child) => inline(child, context));
  const text = inner.trim();
  if (!text) return inner && " ";
  const wrap = (open, close = open) => inner.replace(text, () => open + text + close);
  if (node.name === "a") {
    const href = address(attribute(node, "href") ?? "", context);
    return href ? wrap("[", `](${href})`) : inner;
  }
  if (["code", "kbd", "samp"].includes(node.name)) return wrap("`");
  if (["strong", "b"].includes(node.name)) return wrap("**");
  if (node.name === "sup") return `^${text}`;
  if (node.name === "sub") return `_${text}`;
  return inner;
}
const line = (node, context) => squash(inline(node, context)).trim();
const lineOf = (nodes, context) => squash(join(nodes, (node) => inline(node, context))).trim();

const isBlock = (node) =>
  isElement(node) &&
  !dropped(node) &&
  (BLOCKS.has(node.name) || isCard(node) || (node.name !== "a" && visible(node).some(isBlock)));
/** A link with several texts inside: a name, then what describes it. */
const isCard = (node) =>
  node.name === "a" &&
  leaves(node).length > 1 &&
  !visible(node).some((child) => isText(child) && child.value.trim());

/** The separate texts inside a card or a list item. */
function leaves(node) {
  const children = visible(node).filter((child) => !isText(child) || child.value.trim());
  if (!children.length) return [];
  const apart = children.every(
    (child) => isElement(child) && !["math", "code", "sub", "sup"].includes(child.name),
  );
  if (!apart) return [words(node)].filter(Boolean);
  return children.flatMap(leaves);
}

const sentence = (texts) =>
  texts.reduce(
    (all, text) => (all ? `${all}${/[.:;,!?·]$/.test(all) ? "" : ","} ${text}` : text),
    "",
  );
const entry = (title, href, rest) =>
  `- ${href ? `[${title}](${href})` : title}${rest.length ? `: ${sentence(rest)}` : ""}`;

function card(node, context) {
  const [title = "", ...rest] = leaves(node);
  return entry(title, address(attribute(node, "href") ?? "", context), rest);
}

function table(node, context) {
  const rows = [];
  const visit = (parent) => {
    for (const child of visible(parent)) {
      if (child.name === "tr")
        rows.push(
          visible(child)
            .filter((cell) => cell.name === "th" || cell.name === "td")
            .map((cell) => {
              const parts = visible(cell).filter((part) => !isText(part) || part.value.trim());
              const text =
                parts.length > 1 && parts.every(isElement)
                  ? parts
                      .map((part) => line(part, context))
                      .filter(Boolean)
                      .join(", ")
                  : lineOf(parts, context);
              return text.replaceAll("|", "\\|");
            }),
        );
      else if (["thead", "tbody", "tfoot"].includes(child.name)) visit(child);
    }
  };
  visit(node);
  const width = Math.max(0, ...rows.map((row) => row.length));
  if (!width || rows.length < 2) return rows.flat().filter(Boolean);
  const print = (row) => `| ${Array.from({ length: width }, (_, i) => row[i] ?? "").join(" | ")} |`;
  return [[print(rows[0]), `|${" --- |".repeat(width)}`, ...rows.slice(1).map(print)].join("\n")];
}

/** A step of a path or a course (features/study/path): its title, kind and time. */
function step(node, context) {
  const named = (name) => words(find(node, (child) => hasClass(child, name)));
  const time = find(node, (child) => attribute(child, "data-time") !== undefined);
  const link = find(node, (child) => child.name === "a");
  return entry(
    named("step-title"),
    link && address(attribute(link, "href") ?? "", context),
    [named("step-kind"), time ? attribute(time, "data-time") : ""].filter(Boolean),
  );
}

function list(node, context) {
  const items = visible(node).filter((child) => child.name === "li");
  return items
    .map((item, index) => {
      if (hasClass(item, "step")) return step(item, context);
      const children = visible(item).filter((child) => !isText(child) || child.value.trim());
      const mark = node.name === "ol" ? `${index + 1}. ` : "- ";
      // A link and then short texts about it is one row.
      const [first, ...rest] = children;
      if (
        first?.name === "a" &&
        !isCard(first) &&
        rest.length &&
        rest.every((child) => child.name === "p")
      )
        return entry(
          words(first),
          address(attribute(first, "href") ?? "", context),
          rest.map((child) => line(child, context)).filter(Boolean),
        );
      const own = blocks(item.children ?? [], context).map((part) =>
        part.replace(/^#+ (.*)$/, "**$1**"),
      );
      if (!own.length) return "";
      if (own.length === 1 && own[0].startsWith("- ")) return own[0];
      return mark + own.join("\n").replaceAll("\n", `\n${" ".repeat(mark.length)}`);
    })
    .filter(Boolean)
    .join("\n");
}

function code(node) {
  const raw = (child) =>
    isText(child) ? decode(child.value) : (child.children ?? []).map(raw).join("");
  return `\`\`\`\n${raw(node).replace(/^\n|\s+$/g, "")}\n\`\`\``;
}

/** A live lab: a sentence and the link, because its state is in the browser. */
function lab(node, context) {
  const stage = find(node, (child) => attribute(child, "data-lab") !== undefined);
  const id = stage && attribute(stage, "data-lab");
  const title = words(find(node, (child) => hasClass(child, "lab-title")));
  const goal = words(find(node, (child) => attribute(child, "data-first") === ""));
  const about = visible(node)
    .filter((child) => child.name === "p" && attribute(child, "data-first") === undefined)
    .map((child) => line(child, context));
  const link = context.page !== `/labs/${id}` && address(`/labs/${id}`, context);
  const name = link ? `Interactive lab: [${title}](${link}).` : "This lab runs in a browser.";
  return [[name, goal, ...about].filter(Boolean).join(" ")];
}

/** A quiz runs in the browser. Its questions are in the props of the island, not in the page. */
function quiz(node, context) {
  const island = find(node, (child) => child.name === "astro-island");
  const count = (attribute(island ?? node, "props") ?? "").match(/"prompt":/g)?.length ?? 0;
  return [
    `${count ? `${count} questions` : "The questions"} with answers: ${SITE}${context.page}#quiz`,
  ];
}

/** The text of a heading, with its link when the whole heading is one. */
function headline(node, context) {
  const link = find(node, (child) => child.name === "a");
  const href = link && address(attribute(link, "href") ?? "", context);
  const text = words(node);
  return href && words(link) === text ? `[${text}](${href})` : text;
}

function block(node, context) {
  if (/^h[1-6]$/.test(node.name)) {
    const text = node.name === "h1" ? words(node) : headline(node, context);
    return text ? [`${"#".repeat(Number(node.name[1]))} ${text}`] : [];
  }
  if (hasClass(node, "lab") && find(node, (child) => attribute(child, "data-lab") !== undefined))
    return lab(node, context);
  if (attribute(node, "data-quiz") !== undefined) return quiz(node, context);
  if (attribute(node, "data-figure") !== undefined) {
    const title = words(find(node, (child) => hasClass(child, "fx-title")));
    const readout = words(find(node, (child) => hasClass(child, "fx-readout")));
    return title ? [`Interactive figure: ${[title, readout].filter(Boolean).join(". ")}`] : [];
  }
  if (isCard(node)) return [card(node, context)];
  switch (node.name) {
    case "hr":
      return [];
    case "pre":
      return [code(node)];
    case "table":
      return table(node, context);
    case "ul":
    case "ol":
      return [list(node, context)].filter(Boolean);
    case "blockquote":
      return [blocks(node.children, context).join("\n\n").replace(/^/gm, "> ")];
    case "details": {
      const summary = visible(node).find((child) => child.name === "summary");
      const rest = blocks(
        node.children.filter((child) => child !== summary),
        context,
      );
      return rest.length ? [`**${words(summary ?? node)}**`, ...rest] : [];
    }
    case "dl": {
      const rows = [];
      const visit = (parent) => {
        for (const child of visible(parent)) {
          if (child.name === "dt") rows.push([words(child), []]);
          else if (child.name === "dd") rows.at(-1)?.[1].push(line(child, context));
          else visit(child);
        }
      };
      visit(node);
      return rows.length
        ? [rows.map(([term, values]) => `- ${term}: ${sentence(values)}`).join("\n")]
        : [];
    }
    default:
      return blocks(node.children ?? [], context);
  }
}

/** The paragraphs, headings, lists and tables of some nodes. */
function blocks(nodes, context) {
  const out = [];
  let run = [];
  const flush = () => {
    const text = join(run, (node) => inline(node, context))
      .replace(/ *\n */g, "\n")
      .trim();
    if (text) out.push(text);
    run = [];
  };
  for (const node of nodes) {
    if (isBlock(node)) {
      flush();
      out.push(...block(node, context));
    } else run.push(node);
  }
  flush();
  return out;
}

/** Rows of links can come as separate blocks. They are one list. */
const document = (parts) =>
  parts
    .map(
      (part, i) =>
        (i && /^- /.test(part) && /^- /.test(parts[i - 1]) ? "\n" : i ? "\n\n" : "") + part,
    )
    .join("");

const headingOf = (html) =>
  words(parse(/<h1[\s>].*?<\/h1>/s.exec(html)?.[0] ?? "")) ||
  decode(/<title>([^<]*)/.exec(html)?.[1] ?? "");
const metaOf = (html, name) =>
  decode(new RegExp(`<meta name="${name}" content="([^"]*)"`).exec(html)?.[1] ?? "");

/**
 * @param {string} html a built page
 * @param {string} page its path
 * @param {ReadonlySet<string>} copies the paths of all pages with a copy
 */
export function markdownOf(html, page, copies = new Set()) {
  const start = html.indexOf("<main");
  const end = html.lastIndexOf("</main>");
  if (start < 0 || end < start) throw new Error(`${page}: the page has no <main>.`);
  const context = { page, copies };
  const parts = blocks(parse(html.slice(start, end + 7)).children, context);
  const h1 = parts.findIndex((part) => part.startsWith("# "));
  if (h1 < 0) throw new Error(`${page}: the page has no H1.`);
  const [title] = parts.splice(h1, 1);
  const text = (rows) => `${document([title, SITE + page, ...rows])}\n`;
  // A page that is only a live tool says what it is.
  if (parts.join("").length < 400) parts.unshift(metaOf(html, "description"));
  const full = text(parts.filter(Boolean));
  if (Buffer.byteLength(full) <= LIMIT) return full;
  // A long list keeps the links. Each page has its own description.
  return text(parts.map((part) => part.replace(/^(- \[.*?\]\(\S*?\)):.*$/gm, "$1")));
}

const routeOf = (file) => (file === "index.html" ? "/" : `/${file.slice(0, -5)}`);
async function htmlFiles(root, folder = "") {
  const entries = await readdir(path.join(root, folder), { withFileTypes: true });
  const nested = await Promise.all(
    entries.map((entry) => {
      const name = folder ? `${folder}/${entry.name}` : entry.name;
      if (entry.isDirectory()) return htmlFiles(root, name);
      return entry.name.endsWith(".html") ? [name] : [];
    }),
  );
  return nested.flat().sort();
}

/** Tool pages that have no copy but are a good answer to a wrong address. */
const TOOLS = new Set([
  "/sandbox",
  "/settings",
  "/review",
  "/practice",
  "/ranks",
  "/duel",
  "/daily",
]);

/** The map is a live board, so its copy is the list of all levels. */
function levelList(html, pages) {
  const levels = pages.filter(({ page }) => page.startsWith("/l/"));
  if (!levels.length) throw new Error("/map: the build has no level pages.");
  const rows = levels.map(({ page, html }) => {
    const meta = /<ul class="level-meta">(.*?)<\/ul>/s.exec(html)?.[1] ?? "";
    const chips = [...meta.matchAll(/<li[^>]*>([^<]*)/g)].map(([, text]) => decode(text));
    return entry(headingOf(html), SITE + copyPath(page), chips);
  });
  return `${document([
    `# ${headingOf(html)}`,
    `${SITE}/map`,
    metaOf(html, "description"),
    `These ${levels.length} levels have a page with their goals and limits. The others are only in the game.`,
    rows.join("\n"),
  ])}\n`;
}

/** The API fills the title of these pages for each request. */
const SHELLS = {
  "/daily": { title: "Daily board", line: "A new system design level each day (UTC), with ranks." },
};

/** Writes the copies, the index of the pages for the 404 answers and the one for the search. */
export async function writeMarkdown(root) {
  const pages = [];
  for (const file of await htmlFiles(root)) {
    const html = await readFile(path.join(root, file), "utf8");
    const page = routeOf(file);
    const copy = /<meta name="robots" content="index, follow"/.test(html);
    if (copy || TOOLS.has(page)) pages.push({ page, html, copy });
  }
  const copies = new Set(pages.filter(({ copy }) => copy).map(({ page }) => page));
  const failures = [];
  const texts = new Map();
  for (const { page, html, copy } of pages) {
    if (!copy) continue;
    const text = page === "/map" ? levelList(html, pages) : markdownOf(html, page, copies);
    const size = Buffer.byteLength(text);
    if (size > LIMIT) failures.push(`${page}: ${size} bytes`);
    const file = path.join(root, copyPath(page));
    await mkdir(path.dirname(file), { recursive: true });
    await writeFile(file, text);
    texts.set(page, text);
  }
  if (failures.length)
    throw new Error(`A Markdown copy must have ${LIMIT} bytes or fewer: ${failures.join(", ")}`);
  const rows = pages.map(({ page, html, copy }) => ({
    path: page,
    ...(SHELLS[page] ?? { title: headingOf(html), line: metaOf(html, "description") }),
    copy,
    text: texts.get(page) ?? "",
  }));
  await writeFile(path.join(root, "page-index.json"), JSON.stringify(pageIndex(rows)));
  await writeFile(path.join(root, "search-index.json"), JSON.stringify(textIndex(rows)));
  return copies.size;
}

export function markdownPages() {
  return {
    name: "cogore-markdown-pages",
    hooks: {
      "astro:build:done": async ({ dir, logger }) => {
        const count = await writeMarkdown(fileURLToPath(dir));
        logger.info(`Wrote ${count} Markdown copies, page-index.json and search-index.json.`);
      },
    },
  };
}
