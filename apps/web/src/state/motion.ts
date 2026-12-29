import type { MotionMode } from "@cogore/ui";
import { computed, signal } from "@preact/signals-core";

const media =
  typeof window === "undefined" ? undefined : matchMedia("(prefers-reduced-motion: reduce)");
const deviceReduced = signal(media?.matches ?? false);
const appReduced = signal(false);

/** An in-app preference can add reduced motion. It cannot disable the OS preference. */
export const reducedMotion = computed(() => appReduced.value || deviceReduced.value);
export const motionMode = computed<MotionMode>(() => (reducedMotion.value ? "reduced" : "full"));

export function setMotionPreference(reduced: boolean): void {
  appReduced.value = reduced;
}

media?.addEventListener("change", (event) => {
  deviceReduced.value = event.matches;
});

if (typeof document !== "undefined") {
  reducedMotion.subscribe((reduced) => {
    document.documentElement.dataset.reducedMotion = String(reduced);
    document.documentElement.dataset.motion = reduced ? "reduced" : "full";
  });
}
