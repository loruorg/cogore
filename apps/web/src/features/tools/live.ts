import { cleanValues, startValues, type Values } from "./tool";
import { tools } from "./tools";

/** Calculates again at each input and keeps the inputs in the address, so a result can be shared. */
export function startTool(root: HTMLElement): void {
  const tool = tools.find((item) => item.id === root.dataset.tool);
  const form = root.querySelector("form");
  const rows = root.querySelector("[data-rows]");
  const steps = root.querySelector("[data-steps]");
  if (!tool || !form || !rows || !steps) return;
  const start = startValues(tool);
  const inputs = [...form.querySelectorAll<HTMLInputElement | HTMLSelectElement>("[name]")];

  const read = (): Values =>
    cleanValues(
      tool,
      Object.fromEntries(
        inputs.map((input) => [input.name, input.value === "" ? undefined : Number(input.value)]),
      ),
    );
  const show = () => {
    const values = read();
    const result = tool.calculate(values);
    rows.replaceChildren(
      ...result.rows.map(({ label, value }) => {
        const row = document.createElement("div");
        const name = document.createElement("dt");
        const number = document.createElement("dd");
        name.textContent = label;
        number.textContent = value;
        row.append(name, number);
        return row;
      }),
    );
    steps.replaceChildren(
      ...result.steps.map((text) => {
        const step = document.createElement("li");
        step.textContent = text;
        return step;
      }),
    );
    const query = new URLSearchParams(
      Object.entries(values)
        .filter(([id, value]) => value !== start[id])
        .map(([id, value]) => [id, String(value)]),
    ).toString();
    history.replaceState(history.state, "", `${location.pathname}${query ? `?${query}` : ""}`);
  };

  const query = new URLSearchParams(location.search);
  for (const input of inputs) {
    const value = query.get(input.name);
    if (value !== null && value !== "" && Number.isFinite(Number(value))) input.value = value;
  }
  form.addEventListener("submit", (event) => event.preventDefault());
  form.addEventListener("input", show);
  // An input outside its limits shows the value that the result used.
  form.addEventListener("change", () => {
    const values = read();
    for (const input of inputs) input.value = String(values[input.name]);
    show();
  });
  if (query.size) show();
}
