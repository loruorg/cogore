import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import previews from "../../../features/previews/previews.json";

/** Link previews of the main pages, drawn by hand with tools/page-images.mjs. */
export const getStaticPaths = () =>
  Object.entries(previews).map(([id, { sha256 }]) => ({
    params: { hash: sha256 },
    props: { id, sha256 },
  }));

export async function GET({ props }: { props: { id: string; sha256: string } }) {
  const { id, sha256 } = props;
  const data = await readFile(resolve("src/features/previews", `${id}.png`));
  if (createHash("sha256").update(data).digest("hex") !== sha256)
    throw new Error(`The preview of ${id} changed. Run node tools/page-images.mjs again.`);
  return new Response(new Uint8Array(data), { headers: { "Content-Type": "image/png" } });
}
