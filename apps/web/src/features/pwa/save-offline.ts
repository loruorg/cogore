import { canSaveOffline, type PathProgress, pathSaved, savePathOffline } from "./save-path";

interface Words {
  save: string;
  stop: string;
  saving: string;
  saved: string;
  firstVisit: string;
  failed: string;
}
export const fill = (text: string, values: Record<string, number>): string =>
  text.replace(/\{(\w+)\}/gu, (whole, key: string) => String(values[key] ?? whole));

/** What a finished save means, with the levels that it leaves out. */
export const savedText = (words: Words, state: PathProgress): string =>
  state.firstVisit
    ? `${words.saved} ${fill(words.firstVisit, { count: state.firstVisit })}`
    : words.saved;

export async function mountSaveOffline(root: HTMLElement): Promise<void> {
  const id = root.dataset.saveOffline;
  const button = root.querySelector("button");
  const status = root.querySelector("p");
  if (!id || !button || !status || !canSaveOffline()) return;
  const words = JSON.parse(root.dataset.words ?? "{}") as Words;
  const before = await pathSaved(id);
  if (before) {
    button.hidden = true;
    status.textContent = savedText(words, before);
  }
  root.hidden = false;
  let running: AbortController | undefined;
  button.addEventListener("click", async () => {
    if (running) {
      running.abort();
      return;
    }
    const control = new AbortController();
    running = control;
    button.textContent = words.stop;
    status.textContent = "";
    try {
      const state = await savePathOffline(id, {
        signal: control.signal,
        course: root.hasAttribute("data-course"),
        progress: ({ done, total }) => {
          status.textContent = fill(words.saving, { done, total });
        },
      });
      button.hidden = true;
      status.textContent = savedText(words, state);
    } catch {
      // What is saved stays, so the next try continues from here.
      status.textContent = control.signal.aborted ? "" : words.failed;
    } finally {
      running = undefined;
      button.textContent = words.save;
    }
  });
}
