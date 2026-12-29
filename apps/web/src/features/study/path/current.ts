import previous from "./previous.json";

const key = "cogore:path";
/** The path that the learner walks now. It stays on this device. */
export function currentPath(): string | null {
  try {
    const id = localStorage.getItem(key);
    return id && Object.hasOwn(previous, id) ? previous[id as keyof typeof previous] : id;
  } catch {
    return null;
  }
}
export function choosePath(id: string) {
  try {
    localStorage.setItem(key, id);
  } catch {
    // Without storage the first path that has the lesson gives the next step.
  }
}
