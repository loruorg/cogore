import { fill } from "../../../lib/fill";
import type { StudySnapshot } from "../../../state/study";
import { startTracks } from "./tracks";

/** Every word of the search must start a word of the text: "att mask" finds "attention masks". */
export function matches(text: string, search: string): boolean {
  const words = text.toLowerCase().split(/[^\p{L}\p{N}]+/u);
  return search
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean)
    .every((part) => words.some((word) => word.startsWith(part)));
}

/** Filters and the state of each lesson. The filter lives in the address, so it can be shared. */
export function startLessonIndex(root: HTMLElement) {
  const form = root.querySelector<HTMLFormElement>("[data-filter]");
  if (!form) return;
  const rows = [...root.querySelectorAll<HTMLElement>("[data-lesson-row]")].map((row) => ({
    row,
    track: row.closest<HTMLElement>("[data-track]")?.dataset.track ?? "",
    text: `${row.querySelector(".lessons-title")?.textContent} ${row.querySelector(".lessons-summary")?.textContent}`,
    facts: row.querySelector("[data-facts]"),
    plain: row.querySelector("[data-facts]")?.textContent ?? "",
  }));
  const names = ["word", "track", "depth"] as const;
  const value = (name: string) => String(new FormData(form).get(name) ?? "").trim();

  const groups = [...root.querySelectorAll<HTMLDetailsElement>("[data-track]")];
  let unfiltered: Set<string> | undefined;
  const filter = () => {
    const [word, track, depth] = names.map(value) as [string, string, string];
    const left = value("left") === "on";
    let found = 0;
    for (const { row, text, track: own } of rows) {
      const show =
        (!track || own === track) &&
        (!depth || row.dataset.depth === depth) &&
        (!left || !["done", "skipped"].includes(row.dataset.status ?? "")) &&
        (!word || matches(text, word));
      row.hidden = !show;
      if (show) found += 1;
    }
    const active = Boolean(word || track || depth || left);
    if (active && !unfiltered)
      unfiltered = new Set(groups.filter((group) => group.open).map((group) => group.id));
    for (const group of groups) {
      group.hidden = !group.querySelector("[data-lesson-row]:not([hidden])");
      if (active) group.open = !group.hidden;
      else if (unfiltered) group.open = unfiltered.has(group.id);
    }
    if (!active) unfiltered = undefined;
    root.toggleAttribute("data-filtered", active);
    const line = root.querySelector("[data-found-line]");
    if (line)
      line.textContent = active
        ? fill((found === 1 ? root.dataset.foundOne : root.dataset.found) ?? "", { count: found })
        : "";
    const none = root.querySelector<HTMLElement>("[data-none]");
    if (none) none.hidden = found > 0;
    const search = new URLSearchParams();
    for (const name of names) if (value(name)) search.set(name, value(name));
    if (left) search.set("left", "on");
    const query = search.toString();
    history.replaceState(
      history.state,
      "",
      `${location.pathname}${query ? `?${query}` : ""}${location.hash}`,
    );
  };
  const draw = (study: StudySnapshot) => {
    for (const { row, facts, plain } of rows) {
      const status = study.lessons.get(row.dataset.lessonRow ?? "")?.status ?? "open";
      row.dataset.status = status;
      if (facts) facts.textContent = status === "open" ? plain : (root.dataset[status] ?? plain);
    }
    filter();
  };

  const query = new URLSearchParams(location.search);
  const left = form.querySelector<HTMLInputElement>('[name="left"]');
  if (left) left.checked = query.get("left") === "on";
  for (const name of names) {
    const field = form.elements.namedItem(name);
    if (field instanceof HTMLInputElement || field instanceof HTMLSelectElement)
      field.value = query.get(name) ?? "";
  }
  form.addEventListener("input", filter);
  form.addEventListener("submit", (event) => event.preventDefault());
  root.querySelector("[data-clear]")?.addEventListener("click", () => {
    form.reset();
    filter();
    form.querySelector<HTMLElement>("input")?.focus();
  });
  startTracks(root, draw);
}
