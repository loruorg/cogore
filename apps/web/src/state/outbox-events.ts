export function outboxChanged() {
  if (typeof document !== "undefined") document.dispatchEvent(new CustomEvent("cogore:outbox"));
  else if ("clients" in globalThis)
    void (globalThis as unknown as ServiceWorkerGlobalScope).clients.matchAll().then((clients) => {
      for (const client of clients) client.postMessage({ type: "OUTBOX_CHANGED" });
    });
}
