import { houseThemes, themeVariables } from "@cogore/ui";
import { guest, readSettings, type Settings } from "../state/local";
import { setMotionPreference } from "../state/motion";
import { setHapticsEnabled } from "./haptics";

let settings: Settings | undefined;
const lightDevice = "(prefers-color-scheme: light)";

/** The theme of a visitor with no choice of their own: the device, or a dark mode extension. */
const deviceTheme = () =>
  document.documentElement.dataset.darkExtension !== "true" && matchMedia(lightDevice).matches
    ? "white-mask"
    : "oxblood";

export function applyAppearance(value: Settings) {
  settings = value;
  const theme =
    houseThemes.find(
      (theme) => theme.id === (value.prefs.followOsTheme ? deviceTheme() : value.prefs.theme),
    ) ?? houseThemes[0];
  if (!theme) return;
  const root = document.documentElement;
  root.dataset.theme = theme.id;
  root.style.colorScheme = theme.appearance;
  setMotionPreference(value.prefs.reducedMotion);
  setHapticsEnabled(value.prefs.vibration ?? true);
  for (const [name, color] of Object.entries(themeVariables(theme)))
    root.style.setProperty(name, color);
  // The browser bar and the phone status bar follow the theme, not only the device scheme.
  for (const meta of document.querySelectorAll<HTMLMetaElement>('meta[name="theme-color"]'))
    meta.content = theme.colors.mask;
  root.style.setProperty("--board-label-size", `${value.prefs.boardLabelSizePx}px`);
  root.dataset.routing = value.prefs.routing;
  try {
    // Only a choice is saved. The device can have another scheme on the next visit.
    if (value.prefs.followOsTheme) localStorage.removeItem("cogore:theme");
    else localStorage.setItem("cogore:theme", theme.id);
    localStorage.setItem("cogore:reduced-motion", value.prefs.reducedMotion ? "1" : "0");
  } catch {
    // Storage can be off. The theme then applies after this script runs.
  }
  document.dispatchEvent(new CustomEvent("cogore:appearance"));
}

/**
 * Dark Reader recolors a page that has no dark theme. This one has its own, and boards and
 * diagrams keep their colors only there. So show it, and lock the extension out.
 */
function yieldToOwnDark() {
  const root = document.documentElement;
  if (root.dataset.darkreaderScheme !== "dark") return;
  root.dataset.darkExtension = "true";
  if (!document.querySelector('meta[name="darkreader-lock"]')) {
    const lock = document.createElement("meta");
    lock.name = "darkreader-lock";
    document.head.append(lock);
  }
  if (settings) applyAppearance(settings);
}

if (typeof window !== "undefined") {
  yieldToOwnDark();
  new MutationObserver(yieldToOwnDark).observe(document.documentElement, {
    attributeFilter: ["data-darkreader-scheme"],
  });
  // iOS Safari shows :active (the press state of every control) only when the page
  // listens to touches. This listener is passive and does nothing else.
  document.addEventListener("touchstart", () => {}, { passive: true });
  void guest().catch(() => {});
  void readSettings()
    .then(applyAppearance)
    .catch(() => {});
  document.addEventListener("cogore:settings", (event) =>
    applyAppearance((event as CustomEvent<Settings>).detail),
  );
  matchMedia(lightDevice).addEventListener("change", () => {
    if (settings?.prefs.followOsTheme) applyAppearance(settings);
  });
}
