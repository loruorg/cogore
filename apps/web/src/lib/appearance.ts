import { houseThemes, themeVariables } from "@cogore/ui";
import { guest, readSettings, type Settings } from "../state/local";
import { setMotionPreference } from "../state/motion";
import { setHapticsEnabled } from "./haptics";

let settings: Settings | undefined;
export function applyAppearance(value: Settings) {
  settings = value;
  const theme =
    houseThemes.find(
      (theme) =>
        theme.id ===
        (value.prefs.followOsTheme
          ? matchMedia("(prefers-color-scheme: light)").matches
            ? "white-mask"
            : "oxblood"
          : value.prefs.theme),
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
    localStorage.setItem("cogore:theme", theme.id);
    localStorage.setItem("cogore:reduced-motion", value.prefs.reducedMotion ? "1" : "0");
  } catch {
    // Storage can be off. The theme then applies after this script runs.
  }
  document.dispatchEvent(new CustomEvent("cogore:appearance"));
}
if (typeof window !== "undefined") {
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
  matchMedia("(prefers-color-scheme: light)").addEventListener("change", () => {
    if (settings?.prefs.followOsTheme) applyAppearance(settings);
  });
}
