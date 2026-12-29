import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import previews from "../../../features/labs/previews.json";

/** The gallery and social cards use the same file. A release only copies the checked PNG. */
export const getStaticPaths = () =>
  Object.entries(previews).map(([id, { sha256 }]) => ({
    params: { hash: sha256 },
    props: { id, sha256 },
  }));

export async function GET({ props }: { props: { id: string; sha256: string } }) {
  const { id, sha256 } = props;
  const data = await readFile(resolve("src/features/labs", id, "preview.png"));
  if (createHash("sha256").update(data).digest("hex") !== sha256)
    throw new Error(`Update the preview for ${id} with node tools/lab-images.mjs.`);
  return new Response(new Uint8Array(data), { headers: { "Content-Type": "image/png" } });
}
