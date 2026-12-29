import { gauge } from "../kit/gauge";
import { initial, layout, type Page, type State } from "./model";

function page(page: Page, size: number) {
  const cells = Array.from(
    { length: size },
    (_, i) =>
      `<span data-slot="${i < page.prefix ? (page.copy ? "copy" : "prefix") : i < page.prefix + page.written ? "new" : "empty"}"></span>`,
  );
  return `<div class="lab-kv-pages-page" data-placeholder="${!page.prefix && !page.written}" aria-label="${page.prefix} prefix tokens, ${page.written} reply tokens" role="img">${cells.join("")}</div>`;
}
export function draw(state: State) {
  const q = layout(state);
  const group = (owner: Page["owner"]) =>
    q.pages
      .filter((p) => p.owner === owner)
      .map((p) => page(p, state.size))
      .join("");
  const branch = (owner: "a" | "b") =>
    `<div><b>Reply ${owner.toUpperCase()} · ${state[owner]}</b><div class="lab-kv-pages-stack">${group(owner) || page({ owner, copy: false, written: 0, prefix: 0 }, state.size)}</div></div>`;
  const pass = state.shared && q.pages.length <= 4 && q.copied === 0 && state.a * state.b > 0;
  const note = q.copied
    ? `Reply ${q.pages.find((p) => p.copy)?.owner.toUpperCase()} copies ${q.copied} prefix tokens. The other reply keeps the old page.`
    : !state.shared
      ? "Each reply stores its own prefix."
      : state.prefix % state.size
        ? "A write will split the last shared page."
        : "The replies can share every page of the prefix.";
  return (
    `<div class="lab-kv-pages-tree">
 <div class="lab-kv-pages-ruler"><i style="left:${(100 * (state.prefix - 8)) / 8}%">↔</i></div>
 <div>Shared prefix · ${q.common} / ${state.prefix} tokens</div>
 <div class="lab-kv-pages-stack">${group("both") || "<span>No shared page</span>"}</div>
 <svg height="40" viewBox="0 0 320 40" preserveAspectRatio="none" width="100%" aria-hidden="true"><path d="M160 1V10Q160 18 147 18H85Q77 18 77 27V36 M160 10Q160 18 173 18H235Q243 18 243 27V36" fill="none" stroke="var(--copper)" stroke-width="2" stroke-dasharray="${q.common ? "none" : "4 6"}"/><path d="M72 31l5 6 5-6m156 0 5 6 5-6" stroke="var(--silk)" fill="none" stroke-width="2"/></svg>
 <div class="lab-kv-pages-branches">${branch("a")}${branch("b")}</div>
 </div>` +
    gauge(
      [
        ["Pages", String(q.pages.length)],
        ["Empty slots", String(q.empty)],
        ["KV memory", `${q.mib} MiB`],
      ],
      note,
      pass,
    )
  );
}
export function still() {
  return (
    `<div>${draw({ ...initial, a: 1, b: 1 })}</div>` +
    "<p>Each page has eight slots. Both replies share eight of 13 prefix tokens. Each private page holds five prefix tokens and one new token.</p>"
  );
}
