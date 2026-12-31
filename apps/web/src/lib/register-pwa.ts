let registrationStarted: Promise<void> | undefined;
export function registerOffline(): Promise<void> {
  registrationStarted ??= register().catch((error) => {
    registrationStarted = undefined;
    throw error;
  });
  return registrationStarted;
}
// Registration can succeed before the first worker finishes installation. If that
// worker fails, serviceWorker.ready waits forever unless another install succeeds.
async function installed(registration: ServiceWorkerRegistration) {
  if (registration.active || registration.waiting) return true;
  const worker = registration.installing;
  if (!worker) return false;
  return new Promise<boolean>((resolve) => {
    const check = () => {
      if (worker.state === "installing" || worker.state === "parsed") return;
      worker.removeEventListener("statechange", check);
      resolve(worker.state !== "redundant");
    };
    worker.addEventListener("statechange", check);
    check();
  });
}

async function register(): Promise<void> {
  if (!import.meta.env.PROD || !("serviceWorker" in navigator)) return;
  const uncontrolled = !navigator.serviceWorker.controller;
  const start = () => navigator.serviceWorker.register("/sw.js", { scope: "/" });
  let registration = await start();
  if (!(await installed(registration))) {
    if (navigator.onLine) registration = await start();
    if (!(await installed(registration)))
      throw new Error("Offline installation failed. Reconnect and reload the page.");
  }
  // A first visit can load scripts before the worker takes control.
  if (uncontrolled) {
    const cacheLoaded = () => {
      const urls = performance
        .getEntriesByType("resource")
        .map((entry) => entry.name)
        .filter((name) => {
          const url = new URL(name);
          return (
            url.origin === location.origin &&
            (url.pathname.startsWith("/_astro/") || /^\/packs\/[^/]+\/[^/]+$/.test(url.pathname))
          );
        });
      navigator.serviceWorker.controller?.postMessage({
        type: "CACHE_URLS",
        payload: { urlsToCache: [...new Set(urls)] },
      });
    };
    if (navigator.serviceWorker.controller) cacheLoaded();
    else navigator.serviceWorker.addEventListener("controllerchange", cacheLoaded, { once: true });
  }
  // After the open page and the shell are saved: clean up, then fetch ahead on a free line.
  void navigator.serviceWorker.ready.then(async (ready) => {
    ready.active?.postMessage({ type: "PRUNE" });
    if (!navigator.onLine) return;
    // Navigation can cancel the module itself. A later visit resumes the saved pages.
    const background = await import("../features/pwa/background").catch(() => undefined);
    await background?.fetchAhead().catch(() => undefined);
  });
  navigator.serviceWorker.addEventListener("message", (event) => {
    if (event.data?.type === "OUTBOX_CHANGED")
      document.dispatchEvent(new CustomEvent("cogore:outbox"));
  });
  const notify = () => {
    if (registration.waiting && navigator.serviceWorker.controller) {
      document.documentElement.dataset.updateReady = "true";
      document.dispatchEvent(new CustomEvent("cogore:update-ready"));
    }
  };
  // A navigation can start the update before this page subscribes to updatefound.
  const watchUpdate = () => {
    registration.installing?.addEventListener("statechange", notify);
    notify();
  };
  registration.addEventListener("updatefound", watchUpdate);
  watchUpdate();
  // A full navigation can apply a waiting build. Never change an active run. Activate the
  // new worker first and navigate after it takes control: if the next page loaded while
  // the workers change, its style and script requests could fail.
  document.addEventListener(
    "click",
    (event) => {
      const link = event.target instanceof Element ? event.target.closest("a[href]") : null;
      const waiting = registration.waiting;
      if (
        !waiting ||
        !navigator.serviceWorker.controller ||
        event.defaultPrevented ||
        !(link instanceof HTMLAnchorElement) ||
        link.origin !== location.origin ||
        link.target === "_blank" ||
        link.hasAttribute("download") ||
        !(event instanceof MouseEvent) ||
        event.button !== 0 ||
        event.metaKey ||
        event.ctrlKey ||
        event.shiftKey ||
        event.altKey ||
        (link.pathname === location.pathname && link.search === location.search)
      )
        return;
      event.preventDefault();
      const href = link.href;
      let gone = false;
      const go = () => {
        if (gone) return;
        gone = true;
        location.assign(href);
      };
      navigator.serviceWorker.addEventListener("controllerchange", go, { once: true });
      // The worker activates in well under a second; never hold the click longer.
      setTimeout(go, 1500);
      waiting.postMessage({ type: "ACTIVATE_UPDATE" });
    },
    { capture: false },
  );
  document.addEventListener("cogore:activate-update", () => {
    if (!registration.waiting) return;
    navigator.serviceWorker.addEventListener("controllerchange", () => location.reload(), {
      once: true,
    });
    registration.waiting.postMessage({ type: "ACTIVATE_UPDATE" });
  });
}
