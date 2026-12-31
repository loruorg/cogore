import { afterEach, expect, it, vi } from "vitest";

function setup(states: ServiceWorkerState[], active = false) {
  const register = vi.fn(async () => ({
    addEventListener: vi.fn(),
    installing: Object.assign(new EventTarget(), { state: states.shift() }),
    active: active ? new EventTarget() : null,
    waiting: null,
  }));
  const serviceWorker = Object.assign(new EventTarget(), {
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

it("keeps the active worker while an update installs", async () => {
  const register = setup(["installing"], true);
  const { registerOffline } = await import("./register-pwa");
  await registerOffline();
  expect(register).toHaveBeenCalledOnce();
});
