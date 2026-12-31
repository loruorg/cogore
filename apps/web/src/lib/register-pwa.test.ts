import { afterEach, expect, it, vi } from "vitest";

function setup(states: ServiceWorkerState[], active = false) {
  const controller = active ? new EventTarget() : null;
  const register = vi.fn(async () =>
    Object.assign(new EventTarget(), {
      installing: Object.assign(new EventTarget(), { state: states.shift() }),
      active: controller,
      waiting: null,
    }),
  );
  const serviceWorker = Object.assign(new EventTarget(), {
    controller,
    register,
    ready: new Promise(() => {}),
  });
  vi.stubEnv("PROD", true);
  vi.stubGlobal("navigator", { serviceWorker, onLine: true });
  vi.stubGlobal("document", new EventTarget());
  return register;
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
  vi.resetModules();
});

it("restarts a failed first install without waiting forever for a controller", async () => {
  const register = setup(["installing", "installed"]);
  const { registerOffline } = await import("./register-pwa");
  const started = registerOffline();
  const first = await register.mock.results[0]?.value;
  if (!first) throw new Error("Expected a service worker registration.");
  first.installing.state = "redundant";
  first.installing.dispatchEvent(new Event("statechange"));
  await started;
  await registerOffline();
  expect(register).toHaveBeenCalledTimes(2);
});

it("reports a repeated failure and lets the next request try again", async () => {
  const register = setup(["redundant", "redundant", "installed"]);
  const { registerOffline } = await import("./register-pwa");
  await expect(registerOffline()).rejects.toThrow("Offline installation failed");
  expect(register).toHaveBeenCalledTimes(2);
  await registerOffline();
  expect(register).toHaveBeenCalledTimes(3);
});

it("keeps the current worker and announces an update already installing on page load", async () => {
  const register = setup(["installing"], true);
  const ready = vi.fn();
  document.addEventListener("cogore:update-ready", ready);
  Object.assign(document, { documentElement: { dataset: {} } });
  const current = navigator.serviceWorker.controller;
  const { registerOffline } = await import("./register-pwa");
  await registerOffline();
  expect(register).toHaveBeenCalledOnce();
  expect(ready).not.toHaveBeenCalled();
  const registration = await register.mock.results[0]?.value;
  if (!registration) throw new Error("Expected a service worker registration.");
  const replacement = registration.installing;
  Object.assign(registration, { installing: null, waiting: replacement });
  replacement.state = "installed";
  replacement.dispatchEvent(new Event("statechange"));
  expect(ready).toHaveBeenCalledOnce();
  expect(document.documentElement.dataset.updateReady).toBe("true");
  expect(navigator.serviceWorker.controller).toBe(current);

  const next = Object.assign(new EventTarget(), { state: "installing" });
  Object.assign(registration, { active: replacement, waiting: null, installing: next });
  Object.assign(navigator.serviceWorker, { controller: replacement });
  registration.dispatchEvent(new Event("updatefound"));
  expect(ready).toHaveBeenCalledOnce();
  Object.assign(registration, { waiting: next, installing: null });
  next.state = "installed";
  next.dispatchEvent(new Event("statechange"));
  expect(ready).toHaveBeenCalledTimes(2);
  expect(navigator.serviceWorker.controller).toBe(replacement);
});
