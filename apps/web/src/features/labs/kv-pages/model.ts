export const initial = { prefix: 13, size: 8, shared: true, a: 0, b: 0 };
export type State = typeof initial & { first?: "a" | "b" };
export type Owner = "both" | "a" | "b";
export interface Page {
  owner: Owner;
  prefix: number;
  written: number;
  copy: boolean;
}

/** Two sequences fork at the same prefix. The first writer copies only a shared partial page. */
export function layout({ prefix, size, shared, a, b, first = a > 0 ? "a" : "b" }: State) {
  const pages: Page[] = [];
  const tail = prefix % size;
  const copy = shared && tail > 0 && a + b > 0;
  const common = shared ? prefix - (copy ? tail : 0) : 0;
  function add(owner: Owner, reused: number, extra: number, copied = false) {
    while (reused + extra > 0) {
      const cached = Math.min(reused, size);
      const written = Math.min(size - cached, extra);
      pages.push({ owner, prefix: cached, written, copy: copied });
      copied = false;
      reused -= cached;
      extra -= written;
    }
  }
  add("both", common, 0);
  add("a", prefix - common, a, copy && first === "a");
  add("b", prefix - common, b, copy && first === "b");
  const empty = pages.length * size - (prefix * 2 + a + b - common);
  return { pages, empty, common, copied: copy ? tail : 0, mib: (pages.length * size) / 8 };
}
