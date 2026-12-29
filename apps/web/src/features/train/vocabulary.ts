export type Sample = { text: string; matches: [number, number][]; count: number };

const word = /[a-z]+(?:[-'][a-z]+)*/g;

// Only the training side of the lesson split contributes to the word count.
export function vocabulary(corpus: string) {
  const dictionary = new Set(corpus.split("\n", 1)[0]?.match(word));
  const written = new Set<string>();
  return (text: string, prefix = ""): Sample => {
    const matches: Sample["matches"] = [];
    for (const m of text.matchAll(word)) {
      const end = m.index + m[0].length;
      // The prompt and the cut at the end of a preview can leave partial words.
      if (m.index === 0 && /[a-z'-]$/i.test(prefix)) continue;
      if (end === text.length || !dictionary.has(m[0])) continue;
      written.add(m[0]);
      matches.push([m.index, end]);
    }
    return { text, matches, count: written.size };
  };
}

export function highlight(host: HTMLElement, { text, matches }: Sample, prefix = "") {
  const fragments = document.createDocumentFragment();
  let cursor = 0;
  fragments.append(prefix);
  for (const [start, end] of matches) {
    const strong = document.createElement("strong");
    strong.textContent = text.slice(start, end);
    fragments.append(text.slice(cursor, start), strong);
    cursor = end;
  }
  fragments.append(text.slice(cursor));
  host.replaceChildren(fragments);
}
