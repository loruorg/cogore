import { useSyncExternalStore } from "react";
import { isInstallReady, isUpdateReady, subscribe } from "./pwa-events";

export { installApp } from "./pwa-events";
export function useUpdateReady() {
  return useSyncExternalStore(subscribe, isUpdateReady, () => false);
}
export function useInstallReady() {
  return useSyncExternalStore(subscribe, isInstallReady, () => false);
}
