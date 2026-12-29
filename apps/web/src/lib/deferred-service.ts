import { type PageService, serviceFailed } from "./service-failures";

/** A page-owned import gate. Automatic work starts only in a browser that is online. */
export function deferredService<T>(options: {
  id: PageService;
  load: () => Promise<T>;
  start: (module: T) => void | Promise<void>;
  work?: (module: T) => unknown;
  failed?: () => void;
}) {
  const browser = typeof document !== "undefined";
  let wanted = false,
    work = false,
    running = false,
    started = false,
    disposed = false,
    onlineRevision = 0,
    importFailed = false,
    setupFailed = false;
  let module: T | undefined;
  let loading: Promise<T> | undefined;
  const load = () => {
    if (module !== undefined) return Promise.resolve(module);
    loading ??= Promise.resolve()
      .then(options.load)
      .then((value) => {
        module = value;
        return value;
      })
      .finally(() => {
        loading = undefined;
      });
    return loading;
  };
  const publish = () => {
    if (!disposed) serviceFailed(options.id, importFailed || setupFailed);
  };
  const fail = (setup: boolean) => {
    if (disposed) return;
    if (setup) setupFailed = true;
    else importFailed = true;
    publish();
    options.failed?.();
  };
  const pump = () => {
    if (disposed || !browser || !wanted || running || !navigator.onLine) return;
    wanted = false;
    const queued = work;
    work = false;
    const revision = onlineRevision;
    let failed = false,
      loaded = false;
    running = true;
    void load()
      .then(async (value) => {
        if (disposed) return;
        loaded = true;
        if (!started) {
          await options.start(value);
          if (disposed) return;
          started = true;
        }
        if (queued) await options.work?.(value);
        if (!disposed) {
          importFailed = false;
          setupFailed = false;
          publish();
        }
      })
      .catch(() => {
        failed = true;
        wanted = true;
        work ||= queued;
        fail(loaded);
      })
      .finally(() => {
        running = false;
        // An online event can arrive before the failed import settles. Retain
        // that event, but never spin on a cached same-URL import failure.
        if (!failed || revision !== onlineRevision) pump();
      });
  };
  const online = () => {
    onlineRevision++;
    if (!started || work) wanted = true;
    pump();
  };
  if (typeof window !== "undefined") window.addEventListener("online", online);
  return {
    request(queued = false) {
      if (disposed) return;
      wanted = true;
      work ||= queued;
      pump();
    },
    /** A user action loads the module at once. It does not start the service or do queued work. */
    async explicit() {
      try {
        const value = await load();
        if (!disposed) {
          importFailed = false;
          publish();
        }
        return value;
      } catch (error) {
        fail(false);
        throw error;
      }
    },
    dispose() {
      if (disposed) return;
      disposed = true;
      if (typeof window !== "undefined") window.removeEventListener("online", online);
    },
  };
}
