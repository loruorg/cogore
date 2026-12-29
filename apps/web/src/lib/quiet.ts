/** Quiet mode hides XP, streaks, quests and medals on this device. */
const key = "cogore:quiet";
export function quietOn(): boolean {
  try {
    return localStorage.getItem(key) === "1";
  } catch {
    return false;
  }
}
export function setQuiet(on: boolean) {
  try {
    if (on) localStorage.setItem(key, "1");
    else localStorage.removeItem(key);
  } catch {
    // Without storage the choice lasts for this page.
  }
  document.documentElement.toggleAttribute("data-quiet", on);
}
