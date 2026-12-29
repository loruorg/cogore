import { deferredService } from "../lib/deferred-service";

const uploads = deferredService({
  id: "uploads",
  load: () => import("./outbox-upload"),
  start: (module) => module.startOutbox(),
  work: (module) => {
    registerBackgroundSync();
    return module.flushOutbox();
  },
});
export const requestAutomaticUpload = (queued = false) => uploads.request(queued);
export const uploadModule = () => uploads.explicit();

function registerBackgroundSync() {
  if ("serviceWorker" in navigator) {
    void navigator.serviceWorker.ready
      .then((registration) => {
        const sync = (
          registration as ServiceWorkerRegistration & {
            sync?: { register: (name: string) => Promise<void> };
          }
        ).sync;
        return sync?.register("cogore-runs");
      })
      .catch(() => {});
  }
}
