interface InstallPrompt extends Event {
  prompt(): Promise<void>;
  userChoice: Promise<{ outcome: "accepted" | "dismissed" }>;
}
const listeners = new Set<() => void>();
let updateReady = false,
  install: InstallPrompt | null = null,
  installed = false;
function changed() {
  for (const listener of listeners) listener();
}
export function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}
export function isUpdateReady() {
  return updateReady;
}
export function isInstallReady() {
  return !installed && Boolean(install);
}
export async function installApp() {
  const pending = install;
  if (!pending) return;
  install = null;
  changed();
  await pending.prompt();
  await pending.userChoice;
}
if (typeof window !== "undefined") {
  installed = matchMedia("(display-mode: standalone)").matches;
  updateReady = document.documentElement.dataset.updateReady === "true";
  document.addEventListener("cogore:update-ready", () => {
    updateReady = true;
    changed();
  });
  window.addEventListener("beforeinstallprompt", (event) => {
    event.preventDefault();
    install = event as InstallPrompt;
    changed();
  });
  window.addEventListener("appinstalled", () => {
    installed = true;
    install = null;
    changed();
  });
}
