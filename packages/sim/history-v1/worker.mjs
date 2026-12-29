import { archive } from "./authority.mjs";
import { createHistoryEngine, exact } from "./engine.mjs";
import * as v from "./schema/valibot.mjs";
import {
  BoardSnapshotSchema,
  CorePackSchema,
  TestReportSchema,
  WorkQueueViewSchema,
} from "./schema/validators.mjs";
import * as core from "./wasm/cogore_sim_wasm.js";
import * as labs from "./wasm/labs/cogore_sim_labs_wasm.js";

let loading;
const validators = {
  board: (value) => v.parse(BoardSnapshotSchema, value),
  report: (value) => v.parse(TestReportSchema, value),
  view: (value) => v.parse(WorkQueueViewSchema, value),
};
async function bytes(file) {
  const response = await fetch(new URL(file, import.meta.url), {
    credentials: "omit",
    redirect: "error",
    signal: AbortSignal.timeout(15_000),
  });
  if (!response.ok) throw Error("history.unavailable");
  const descriptor = archive.resources[file];
  if (!descriptor) throw Error("history.invalid");
  const reader = response.body?.getReader();
  if (!reader) throw Error("history.unavailable");
  const result = new Uint8Array(descriptor.bytes);
  let length = 0;
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      if (value.length > descriptor.bytes - length) throw Error("history.invalid");
      result.set(value, length);
      length += value.length;
    }
  } finally {
    await reader.cancel().catch(() => {});
  }
  if (length !== descriptor.bytes) throw Error("history.invalid");
  const digest = [...new Uint8Array(await crypto.subtle.digest("SHA-256", result))]
    .map((x) => x.toString(16).padStart(2, "0"))
    .join("");
  if (digest !== descriptor.sha256) throw Error("history.invalid");
  return result;
}
const engine = createHistoryEngine({
  ...archive,
  validators,
  load() {
    loading ??= (async () => {
      const [coreBytes, labBytes] = await Promise.all([
        bytes("wasm/cogore_sim_wasm_bg.wasm"),
        bytes("wasm/labs/cogore_sim_labs_wasm_bg.wasm"),
      ]);
      const packBytes = await bytes(archive.core);
      await core.default({ module_or_path: coreBytes });
      await labs.default({ module_or_path: labBytes });
      if (
        core.sim_version() !== archive.identity.simVersion ||
        labs.sim_version() !== archive.identity.simVersion
      )
        throw Error("history.invalid");
      const pack = v.parse(
        CorePackSchema,
        JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(packBytes)),
      );
      return { core, labs, pack };
    })().catch((error) => {
      loading = undefined;
      throw error;
    });
    return loading;
  },
});
self.addEventListener("message", (event) => {
  const input = event.data;
  try {
    exact(input, ["id", "type", "input"]);
    if (
      !Number.isSafeInteger(input.id) ||
      input.id < 1 ||
      !["open", "command", "close"].includes(input.type) ||
      (input.type === "close" && input.input !== null)
    )
      throw Error("history.invalid");
  } catch {
    engine.close();
    self.postMessage({
      id: Number.isSafeInteger(input?.id) ? input.id : 0,
      ok: false,
      error: "history.invalid",
    });
    return;
  }
  if (input.type === "open") engine.close();
  void (async () => {
    if (input.type === "open") return engine.open(input.input);
    if (input.type === "command") return engine.command(input.input);
    if (input.type === "close") {
      engine.close();
      return null;
    }
    throw Error("history.invalid");
  })().then(
    (value) => self.postMessage({ id: input.id, ok: true, value }),
    (error) => {
      self.postMessage({
        id: Number.isSafeInteger(input?.id) ? input.id : 0,
        ok: false,
        error: ["history.invalid", "history.changed", "history.pending"].includes(error?.message)
          ? error.message
          : "history.unavailable",
      });
    },
  );
});
