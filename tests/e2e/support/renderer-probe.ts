import type { Page } from "@playwright/test";

export type RenderProbe<T> = {
  publish(state: T): void;
  command(callback: (message: unknown) => void): void;
};

/** Run the same GPU probe in the worker and the page fallback, with an ordered command channel. */
export async function installRenderProbe<T>(
  page: Page,
  key: string,
  install: (channel: RenderProbe<T>) => void,
) {
  const init = (key: string, install: (channel: RenderProbe<unknown>) => void) => {
    const target = window as unknown as Record<string, unknown>;
    let worker: Worker | undefined,
      localCommand: ((message: unknown) => void) | undefined,
      sequence = 0;
    const pending = new Map<number, () => void>();
    install({
      publish(state) {
        if (!worker) target[key] = state;
      },
      command(callback) {
        localCommand = callback;
      },
    });
    target[`${key}Command`] = (message: unknown) => {
      const active = worker;
      if (!active) {
        localCommand?.(message);
        return Promise.resolve();
      }
      return new Promise<void>((resolve) => {
        const id = ++sequence;
        pending.set(id, resolve);
        active.postMessage({ renderProbe: key, id, message });
      });
    };
    const NativeWorker = Worker;
    window.Worker = class extends NativeWorker {
      constructor(url: string | URL, options?: WorkerOptions) {
        super(url, options);
        if (!String(url).includes("render-worker-")) return;
        worker = this;
        this.addEventListener("message", (event) => {
          if (event.data?.renderProbe !== key) return;
          event.stopImmediatePropagation();
          if (event.data.id) {
            pending.get(event.data.id)?.();
            pending.delete(event.data.id);
          } else target[key] = event.data.state;
        });
      }
      terminate() {
        if (worker === this) worker = undefined;
        super.terminate();
      }
    };
  };
  await page.addInitScript({
    content: `(${init.toString()})(${JSON.stringify(key)}, ${install.toString()});`,
  });
  await page.route("**/render-worker-*.js", async (route) => {
    const response = await route.fetch();
    const source = `(${install.toString()})({
      publish(state) { postMessage({ renderProbe: ${JSON.stringify(key)}, state }); },
      command(callback) { addEventListener('message', event => {
        if (event.data?.renderProbe !== ${JSON.stringify(key)}) return;
        event.stopImmediatePropagation(); callback(event.data.message);
        postMessage({ renderProbe: ${JSON.stringify(key)}, id: event.data.id });
      }); }
    });\n`;
    await route.fulfill({ response, body: source + (await response.text()) });
  });
}

export async function renderProbeCommand(page: Page, key: string, message: unknown) {
  await page.evaluate(
    ({ key, message }) => {
      const command = (window as unknown as Record<string, (message: unknown) => Promise<void>>)[
        `${key}Command`
      ];
      if (!command) throw new Error("The renderer probe command is missing.");
      return command(message);
    },
    { key, message },
  );
}
