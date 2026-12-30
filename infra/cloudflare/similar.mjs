/**
 * Finds the page that a wrong address means. People and AI agents make up addresses from the
 * name of a subject ("/lesson/kv-cache", "/learn/cache-aside.html").
 *
 * The site build makes the index with `pageIndex` (apps/web/markdown-pages.mjs) and writes it to
 * /page-index.json. The Worker reads it only for an address with no page.
 */

/** Words that say nothing about the subject. */
const FILLER = new Set(["a", "an", "the", "and", "or", "for", "of", "in", "to", "your", "what", "is"]);
const LOCALE = /^\/(?:en|fr|de|zh|ja|es|pt|ko|it|ru|tr)(?=\/)/;

/** One form for a word and its plural: "caches" and "cache", "batches" and "batch". */
const single = (word) =>
  word.length < 4
    ? word
    : (/[a-z]s$/.test(word) && !/(?:ss|us|is)$/.test(word) ? word.slice(0, -1) : word)
        .replace(/ie$/, "y")
        .replace(/e$/, "");

/** The words of an address or a name: "/Lessons/GPU_Costs.html" is lesson, gpu, cost. */
export function wordsOf(text) {
  const words = text
    .toLowerCase()
    .replace(/(?:\.html?)?(?:\.mdx?|\.txt)?$/, "")
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean)
    .map(single);
  const useful = words.filter((word) => !FILLER.has(word));
  return useful.length ? useful : words;
}

/** The same for each order of the words. */
const keyOf = (text) => wordsOf(text).sort().join(" ");
const lastPart = (path) => path.slice(path.lastIndexOf("/") + 1);

/**
 * @param {{ path: string, title: string, line: string, copy: boolean }[]} pages
 * `copy`: the page has a Markdown copy.
 * `names`: the words of an address, its last part or a title, to the number of the one page that
 * has them. `words`: the weight of a word (rare words count more), then the pages with the word
 * in the address and the pages with it in the title.
 */
export function pageIndex(pages) {
  const names = {};
  for (const nameOf of [({ title }) => title, ({ path }) => lastPart(path), ({ path }) => path]) {
    const found = new Map();
    pages.forEach((page, index) => {
      const key = keyOf(nameOf(page));
      if (key) found.set(key, found.has(key) ? -1 : index);
    });
    // The address wins over the last part, and the last part over the title. Words that two
    // pages share name neither.
    for (const [key, index] of found) names[key] = index;
  }
  const places = new Map();
  pages.forEach((page, index) => {
    const address = new Set(wordsOf(page.path));
    for (const word of new Set([...address, ...wordsOf(page.title)])) {
      if (!places.has(word)) places.set(word, [[], []]);
      places.get(word)[address.has(word) ? 0 : 1].push(index);
    }
  });
  const words = {};
  for (const [word, [address, title]] of places) {
    const weight = Math.round(100 * Math.log(1 + pages.length / (address.length + title.length)));
    words[word] = [weight, address, title];
  }
  return { pages: pages.map(({ path, title, line, copy }) => [path, title, line, copy]), names, words };
}

const pageAt = ({ pages }, index) => {
  const [path, title, line, copy] = pages[index];
  return { path, title, line, copy };
};

/** The one page that the address names in other words, or undefined. */
export function namedPage(index, pathname) {
  const address = pathname.replace(LOCALE, "").replace(/\.(?:html?|mdx?|txt)$/, "");
  // A deeper address than the page has, for example /code/rate-limiter/practice.md.
  for (let up = address.lastIndexOf("/"); up > 0; up = address.lastIndexOf("/", up - 1)) {
    const parent = index.pages.findIndex(([path]) => path === address.slice(0, up));
    if (parent >= 0 && index.pages[parent][0].lastIndexOf("/") > 0) return pageAt(index, parent);
  }
  for (const key of [keyOf(address), keyOf(lastPart(address))])
    if (key && Object.hasOwn(index.names, key) && index.names[key] >= 0)
      return pageAt(index, index.names[key]);
  return undefined;
}

/** The changes from one word to the other: add, drop or replace a letter. Stops above `max`. */
function distance(a, b, max) {
  if (Math.abs(a.length - b.length) > max) return max + 1;
  let row = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const next = [i];
    for (let j = 1; j <= b.length; j++)
      next[j] = Math.min(row[j] + 1, next[j - 1] + 1, row[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
    if (Math.min(...next) > max) return max + 1;
    row = next;
  }
  return row[b.length];
}

/** The words that pages use for a word: itself, or the closest ones when it is misspelled. */
function spelled(words, word) {
  if (Object.hasOwn(words, word)) return [word];
  if (word.length < 3) return [];
  let best = [];
  let least = word.length < 7 ? 1 : 2;
  for (const known in words) {
    if (known[0] !== word[0] || known.length < 3) continue;
    const changes = distance(word, known, least);
    if (changes > least) continue;
    if (changes < least) best = [];
    least = changes;
    best.push(known);
  }
  return best.slice(0, 5);
}

/** The pages that share words with the address, the closest first. */
export function similarPages(index, pathname, limit = 10) {
  const { words } = index;
  const asked = [...new Set(wordsOf(pathname.slice(0, 200).replace(LOCALE, "")).slice(0, 12))];
  const hits = new Map();
  let total = 0;
  for (const word of asked) {
    const known = spelled(words, word);
    if (!known.length) continue;
    // Each spelling counts the same, so the other words of the address decide.
    const weight = Math.min(...known.map((name) => words[name][0]));
    total += weight;
    const own = new Map();
    for (const name of known) {
      for (const page of words[name][2]) if (!own.has(page)) own.set(page, weight * 0.7);
      for (const page of words[name][1]) own.set(page, weight);
    }
    for (const [page, hit] of own) hits.set(page, (hits.get(page) ?? 0) + hit);
  }
  const size = (page) => index.pages[page][0].length;
  return (
    [...hits]
      // One common word is not enough when the address has more.
      .filter(([, hit]) => hit >= total * 0.4)
      .sort(([a, x], [b, y]) => y - x || size(a) - size(b) || a - b)
      .slice(0, limit)
      .map(([page]) => pageAt(index, page))
  );
}
