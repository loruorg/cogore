import {
  ExchangeError,
  exportPackage,
  importPackage,
  type Note,
  type Preview,
  readText,
  type Separators,
  sqlite,
  type TextFormat,
} from "@cogore/study/exchange";

export type Request =
  | { notes: Note[] }
  | { input: File | string; format: TextFormat; separators: Separators };
export type Reply = { error: ExchangeError["code"] } | { preview: Preview } | { file: Uint8Array };
async function run(job: Request): Promise<Reply> {
  if ("notes" in job) return { file: await exportPackage(await sqlite(), job.notes) };
  const { input, format, separators } = job;
  if (typeof input !== "string" && /\.(?:apkg|colpkg)$/iu.test(input.name)) {
    const bytes = new Uint8Array(await input.arrayBuffer());
    return { preview: importPackage(await sqlite(), bytes) };
  }
  const text =
    typeof input === "string"
      ? input
      : new TextDecoder("utf-8", { fatal: true }).decode(await input.arrayBuffer());
  return { preview: readText(text, format, separators) };
}

self.onmessage = async (event: MessageEvent<Request>) => {
  try {
    const reply = await run(event.data);
    self.postMessage(reply);
  } catch (error) {
    self.postMessage({ error: error instanceof ExchangeError ? error.code : "invalid" });
  }
};
