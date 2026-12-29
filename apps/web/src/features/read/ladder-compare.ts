import { type CompareStep, type CompareText, compareLine } from "./numbers-format";

/**
 * "Tap two steps to compare." The ladder is a complete table with JavaScript off. This
 * island turns each step name into a toggle button and shows one compare line. A third
 * pick replaces the older one.
 */
export function mountCompare(): void {
  const table = document.querySelector<HTMLTableElement>("[data-ladder]");
  const bar = document.querySelector<HTMLElement>("[data-compare]");
  const line = bar?.querySelector<HTMLElement>("[data-compare-text]");
  const clear = bar?.querySelector<HTMLButtonElement>("[data-compare-clear]");
  if (!table || !bar || !line || !clear) return;
  const text = JSON.parse(table.dataset.text ?? "{}") as CompareText;
  const locale = table.dataset.locale ?? "en";
  const picked: { row: HTMLTableRowElement; step: CompareStep }[] = [];
  const update = () => {
    for (const row of table.querySelectorAll<HTMLTableRowElement>("tr[data-step]")) {
      const on = picked.some((item) => item.row === row);
      row.toggleAttribute("data-picked", on);
      row.querySelector("button")?.setAttribute("aria-pressed", String(on));
    }
    line.textContent = compareLine(
      picked.map((item) => item.step),
      text,
      locale,
    );
    clear.hidden = picked.length === 0;
  };
  for (const row of table.querySelectorAll<HTMLTableRowElement>("tr[data-step]")) {
    const cell = row.querySelector("th");
    const name = cell?.querySelector(".numbers-step");
    if (!cell || !name) continue;
    const button = document.createElement("button");
    button.type = "button";
    button.className = "numbers-pick";
    button.setAttribute("aria-pressed", "false");
    button.append(...name.childNodes);
    name.replaceWith(button);
    const step: CompareStep = {
      name: row.dataset.name ?? "",
      time: row.dataset.time ?? "",
      ms: Number(row.dataset.ms),
    };
    button.addEventListener("click", () => {
      const index = picked.findIndex((item) => item.row === row);
      if (index >= 0) picked.splice(index, 1);
      else {
        if (picked.length === 2) picked.shift();
        picked.push({ row, step });
      }
      update();
    });
  }
  clear.addEventListener("click", () => {
    picked.length = 0;
    update();
    table.querySelector<HTMLButtonElement>("button.numbers-pick")?.focus();
  });
  bar.hidden = false;
  update();
}
