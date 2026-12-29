import type { WorkQueueView } from "@cogore/schema";
import { listenForCompletion } from "../../../state/signin-completion";
import { checkRegistry } from "./cache";
import { historyRegistry } from "./registry.generated";
import { historyOwnerLock, readHistoryRecord } from "./store";
import { type HistoryEntry, HistoryError, type SavedHistory } from "./types";

type Reply = { token: string; ownerGeneration: string; view: WorkQueueView; reportHash?: number[] };
export function findHistoryEntry(saved: SavedHistory): HistoryEntry | undefined {
  checkRegistry(historyRegistry);
  const entries = historyRegistry.entries.filter(
    (entry) =>
      entry.identity.contentVersion === saved.contentVersion &&
      entry.identity.simVersion === saved.simVersion,
  );
  if (entries.length > 1) throw new HistoryError("invalid");
  return entries[0];
}
async function control(
  action: "support" | "status" | "install",
  key: string | null,
  signal: AbortSignal,
): Promise<boolean> {
  const controller = navigator.serviceWorker?.controller;
  if (!controller) return false;
  signal.throwIfAborted();
  return new Promise((resolve, reject) => {
    const channel = new MessageChannel();
    const timer = setTimeout(() => finish(new HistoryError("unavailable")), 35_000);
    const abort = () => finish(new HistoryError("changed"));
    const finish = (error: Error | null, value = false) => {
      clearTimeout(timer);
      signal.removeEventListener("abort", abort);
      channel.port1.close();
      channel.port2.close();
      error ? reject(error) : resolve(value);
    };
    signal.addEventListener("abort", abort, { once: true });
    channel.port1.onmessage = (event) => {
      if (signal.aborted || navigator.serviceWorker.controller !== controller)
        return finish(new HistoryError("changed"));
      const result = event.data;
      if (
        result?.ok !== true ||
        result.value?.version !== historyRegistry.version ||
        typeof result.value.ready !== "boolean"
      )
        return finish(new HistoryError("unavailable"));
      finish(null, result.value.ready);
    };
    try {
      controller.postMessage(
        { type: "COGORE_HISTORY", action, version: historyRegistry.version, key },
        [channel.port2],
      );
    } catch {
      finish(new HistoryError("unavailable"));
    }
  });
}
export async function historyAvailable(entry: HistoryEntry, signal: AbortSignal): Promise<boolean> {
  return (await control("support", null, signal)) && (await control("status", entry.key, signal));
}
export async function downloadHistory(entry: HistoryEntry, signal: AbortSignal): Promise<boolean> {
  return (await control("support", null, signal)) && (await control("install", entry.key, signal));
}

/** One worker per open; no request can move history into the current simulator or stores. */
export function createHistoryClient(ownerId: string | null) {
  let worker: Worker | undefined,
    generation = 0,
    requestId = 0,
    token: string | undefined,
    disposed = false;
  let controller = new AbortController();
  const pending = new Map<
    number,
    {
      resolve: (value: Reply) => void;
      reject: (error: Error) => void;
      timer: ReturnType<typeof setTimeout>;
    }
  >();
  const clear = () => {
    generation++;
    token = undefined;
    controller.abort();
    controller = new AbortController();
    worker?.terminate();
    worker = undefined;
    for (const request of pending.values()) {
      clearTimeout(request.timer);
      request.reject(new HistoryError("changed"));
    }
    pending.clear();
  };
  const changed = () => clear();
  const stopOwner = listenForCompletion(changed);
  navigator.serviceWorker?.addEventListener("controllerchange", changed);
  const live = async (captured: number) => {
    try {
      await historyOwnerLock(ownerId, async () => {});
      if (disposed || captured !== generation) throw new HistoryError("changed");
    } catch (error) {
      if (captured === generation) clear();
      throw error;
    }
  };
  const request = (type: string, input: unknown): Promise<Reply> =>
    new Promise((resolve, reject) => {
      const id = ++requestId;
      if (!worker) {
        reject(new HistoryError("changed"));
        return;
      }
      const timer = setTimeout(() => {
        clear();
        reject(new HistoryError("unavailable"));
      }, 30_000);
      pending.set(id, { resolve, reject, timer });
      worker.postMessage({ id, type, input });
    });
  return {
    async open(saved: SavedHistory, ordinal: number): Promise<Reply> {
      clear();
      const captured = generation;
      await live(captured);
      const latest = await readHistoryRecord(ownerId, saved.key);
      if (JSON.stringify(latest.progress) !== JSON.stringify(saved.progress))
        throw new HistoryError("changed");
      const entry = findHistoryEntry(latest);
      if (!entry || !(await historyAvailable(entry, controller.signal)))
        throw new HistoryError("unavailable");
      await live(captured);
      worker = new Worker(new URL(entry.prefix + entry.worker, location.origin), {
        type: "module",
        name: "cogore-v1-history",
      });
      const created = worker;
      worker.onmessage = (event) => {
        if (worker !== created || generation !== captured) return;
        const reply = event.data,
          slot = pending.get(reply?.id);
        if (!slot) return;
        pending.delete(reply.id);
        clearTimeout(slot.timer);
        if (reply.ok === true) slot.resolve(reply.value);
        else
          slot.reject(
            new HistoryError(
              ["invalid", "changed", "pending"].includes(String(reply.error).slice(8))
                ? (String(reply.error).slice(8) as "invalid" | "changed" | "pending")
                : "unavailable",
            ),
          );
      };
      worker.onerror = () => {
        if (worker === created && generation === captured) clear();
      };
      try {
        const reply = await request("open", {
          bundleKey: entry.key,
          ownerGeneration: String(captured),
          progress: latest.progress,
          ordinal,
        });
        await live(captured);
        if (
          reply.ownerGeneration !== String(captured) ||
          typeof reply.token !== "string" ||
          reply.view?.result.modelVersion !== "work-queue/1"
        )
          throw new HistoryError("invalid");
        token = reply.token;
        return reply;
      } catch (error) {
        if (captured === generation) clear();
        throw error;
      }
    },
    async command(type: "step" | "scrub", value: number): Promise<Reply> {
      const captured = generation,
        current = token;
      try {
        await live(captured);
        if (!current) throw new HistoryError("changed");
        const reply = await request("command", {
          type,
          value,
          token: current,
          ownerGeneration: String(captured),
        });
        await live(captured);
        if (
          reply.token !== current ||
          reply.ownerGeneration !== String(captured) ||
          reply.view?.result.modelVersion !== "work-queue/1"
        )
          throw new HistoryError("invalid");
        return reply;
      } catch (error) {
        if (captured === generation) clear();
        throw error;
      }
    },
    close: clear,
    dispose() {
      disposed = true;
      clear();
      stopOwner();
      navigator.serviceWorker?.removeEventListener("controllerchange", changed);
    },
  };
}
