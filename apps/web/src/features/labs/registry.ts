import type { LabMeta } from "./lab";
import "./labs.css";

/** Build side: every lab folder, by ID. `live.ts` loads in the browser (boot.ts). */
const metas = import.meta.glob<{ meta: LabMeta }>("./*/meta.ts", { eager: true });
const stills = import.meta.glob<{ still(): string }>("./*/still.ts", { eager: true });
/** The styles of each lab as text: a page carries only the labs that it shows. */
const styles = import.meta.glob<string>("./*/style.css", {
  eager: true,
  query: "?inline",
  import: "default",
});

const idOf = (file: string) => file.split("/")[1] ?? "";

export const labs: readonly LabMeta[] = Object.entries(metas).map(([file, module]) => {
  if (module.meta.id !== idOf(file)) throw new Error(`The lab ID must match its folder: ${file}`);
  return module.meta;
});

export function lab(id: string): { meta: LabMeta; still: string; css: string } {
  const meta = labs.find((item) => item.id === id);
  const still = stills[`./${id}/still.ts`];
  if (!meta || !still) throw new Error(`Unknown lab: ${id}`);
  return { meta, still: still.still(), css: styles[`./${id}/style.css`] ?? "" };
}
