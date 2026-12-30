import { copyText } from "../../../lib/clipboard";
import type { LabEnv } from "../lab";
import { snapshots } from "./state";

/** Read the same measurements as the drawing. The copy always reflects the latest change,
 * including one still waiting for the address bar. */
function readings(stage: HTMLElement) {
  return [...stage.querySelectorAll("dd")]
    .slice(0, 3)
    .map((value) =>
      `${value.previousElementSibling?.textContent ?? ""} ${value.textContent}`.trim(),
    )
    .join(" · ");
}

export function share(stage: HTMLElement, env: LabEnv, id: string) {
  const state = snapshots.get(stage);
  const lab = stage.closest<HTMLElement>(".lab");
  if (!lab || !state) return;
  const { signal } = env;
  const dedicated = lab.hasAttribute("data-lab-page");
  const full = lab.querySelector<HTMLAnchorElement>("[data-full-lab]");
  const menu = lab.querySelector<HTMLDetailsElement>("[data-lab-share]");
  const path = `/labs/${id}`;
  const title =
    lab.getAttribute("aria-label") ?? lab.querySelector(".lab-title")?.textContent ?? id;
  const line = menu?.querySelector("p");
  const announce = () => {
    if (line) line.textContent = state.line?.() ?? readings(stage);
  };
  let last = -Infinity;
  let pending: number | undefined;
  let previous = state.code();
  const write = () => {
    pending = undefined;
    const code = state.code();
    if (previous === code) return;
    previous = code;
    if (menu?.open) announce();
    if (full) full.href = path + code;
    if (dedicated && location.hash !== code) {
      history.replaceState(history.state, "", code);
      last = performance.now();
    }
  };
  const schedule = () => {
    if (pending === undefined)
      pending = window.setTimeout(write, Math.max(0, Math.ceil(500 - (performance.now() - last))));
  };
  if (full) full.href = path + previous;
  if (dedicated)
    window.addEventListener(
      "hashchange",
      (event) => {
        if (
          location.hash.startsWith("#v") ||
          (!location.hash && new URL(event.oldURL).hash.startsWith("#v"))
        )
          location.reload();
      },
      { signal },
    );
  if (dedicated || full || menu) {
    for (const event of [
      "input",
      "change",
      "pointerup",
      "keyup",
      "click",
      "lab:result",
      "lab:change",
    ])
      stage.addEventListener(event, schedule, { signal, capture: true });
    signal.addEventListener("abort", () => clearTimeout(pending), { once: true });
  }
  if (!menu) return;
  const send = menu.querySelector<HTMLButtonElement>("[data-send]");
  const embed = menu.querySelector<HTMLButtonElement>("[data-embed]");
  const field = menu.querySelector("input");
  const note = menu.querySelector<HTMLElement>("[role=status]");
  if (!send || !embed || !note || !field) return;
  menu.hidden = false;
  if (typeof navigator.share === "function") send.textContent = send.dataset.send ?? "";
  let confirmation: number | undefined;
  signal.addEventListener("abort", () => clearTimeout(confirmation), { once: true });
  const clear = () => {
    clearTimeout(confirmation);
    note.textContent = "";
    field.hidden = true;
  };
  menu.addEventListener(
    "toggle",
    () => {
      clear();
      if (menu.open) announce();
    },
    { signal },
  );
  document.addEventListener(
    "click",
    (event) => {
      if (menu.open && event.target instanceof Node && !menu.contains(event.target))
        menu.open = false;
    },
    { signal },
  );
  menu.addEventListener(
    "keydown",
    (event) => {
      if (event.key === "Escape") {
        menu.open = false;
        menu.querySelector("summary")?.focus();
      }
    },
    { signal },
  );
  async function sendLink(frame: boolean) {
    if (!note || !field || !state) return;
    clear();
    announce();
    const url = location.origin + path + state.code();
    if (!frame && typeof navigator.share === "function") {
      try {
        await navigator.share({ title, url, text: line?.textContent ?? "" });
        return;
      } catch (error) {
        if (error instanceof DOMException && error.name === "AbortError") return;
      }
    }
    const iframe = document.createElement("iframe");
    iframe.title = title;
    iframe.src = `${location.origin}/embed${path}${state.code()}`;
    iframe.width = "100%";
    iframe.height = String(Math.max(640, stage.offsetHeight + 136));
    iframe.loading = "lazy";
    iframe.style.border = "0";
    const text = frame ? iframe.outerHTML : url;
    try {
      await copyText(text);
      note.textContent = (frame ? note.dataset.embedCopied : note.dataset.copied) ?? "";
      confirmation = window.setTimeout(clear, 2500);
    } catch {
      note.textContent = note.dataset.manual ?? "";
      field.value = text;
      field.hidden = false;
      field.select();
    }
  }
  send.addEventListener("click", () => void sendLink(false), { signal });
  embed.addEventListener("click", () => void sendLink(true), { signal });
}
