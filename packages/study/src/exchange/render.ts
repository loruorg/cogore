import type { Note, Picture } from "./cards.ts";

export const modelName = "Cogore";
export const fieldNames = ["Front", "Back", "Reason", "Lesson"];
export const question = "{{Front}}";
export const answer =
  "{{FrontSide}}<hr id=answer>{{Back}}{{#Reason}}<p>{{Reason}}</p>{{/Reason}}{{#Lesson}}<p>{{Lesson}}</p>{{/Lesson}}";
export const style =
  ".card {font: 20px/1.5 sans-serif; text-align: left; overflow-wrap: anywhere} pre {white-space: pre-wrap} img {max-width: 100%}";

const escapeHtml = (s: string) =>
  s
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("\u001f", " ");
const syntax =
  /```[^\n]*\n([\s\S]*?)```|`([^`\n]+)`|\$\$([^$]+)\$\$|\$([^$\n]+)\$|\*\*([^*\n]+)\*\*/gu;
function html(text: string) {
  const safe = escapeHtml(text);
  let result = "",
    at = 0;
  for (const match of safe.matchAll(syntax)) {
    result += safe.slice(at, match.index).replaceAll("\n", "<br>");
    const [token, block, code, display, math, bold] = match;
    if (block !== undefined) result += `<pre><code>${block}</code></pre>`;
    else if (code) result += `<code>${code}</code>`;
    else if (bold) result += `<strong>${bold}</strong>`;
    else result += display ? `\\[${display}\\]` : `\\(${math}\\)`;
    at = match.index + token.length;
  }
  return result + safe.slice(at).replaceAll("\n", "<br>");
}
async function digest(value: string) {
  const data = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(value));
  return Array.from(new Uint8Array(data).slice(0, 12), (n) => n.toString(16).padStart(2, "0")).join(
    "",
  );
}
export async function render(note: Note) {
  const guid = await digest(`cogore:${note.key}`);
  const marker = `cogore_id_${guid}`;
  const fields = {
    Front: html(note.front),
    Back: html(note.back),
    Reason: html(note.why ?? ""),
    Lesson: note.lesson
      ? `<a href="https://cogore.com/lessons/${encodeURIComponent(note.lesson)}">${escapeHtml(note.deck.at(-1) ?? note.lesson)}</a>`
      : "",
  };
  const media = new Map<string, Picture>();
  for (const pic of note.images ?? []) {
    const name = `cogore-${await digest(pic.base64)}.${pic.type}`;
    fields[pic.side === "front" ? "Front" : "Back"] += `<br><img src="${name}">`;
    media.set(name, pic);
  }
  const tags = [
    ...new Set([
      "cogore",
      marker,
      ...note.tags.filter((t) => !t.startsWith("cogore_id_") && /^[\p{L}\p{N}_.:/+-]+$/u.test(t)),
    ]),
  ];
  const deck = note.deck.map((part) => part.replaceAll("\u001f", " ").replace(/:+/gu, " ").trim());
  return { guid, marker, fields, tags, media, deck };
}
