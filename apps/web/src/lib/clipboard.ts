import { feedback } from "./feedback";

/** Copies text and confirms it with a sound. It fails when the browser gives no access. */
export async function copyText(text: string) {
  await navigator.clipboard.writeText(text);
  feedback("copy");
}
