import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { parseArgs } from "node:util";
import { interviewText } from "../apps/web/src/features/interview/questions.ts";
import en from "../packages/i18n/messages/en.json" with { type: "json" };
import {
  caseLines,
  pronounce,
  spokenLines,
  voices,
} from "../packages/study/src/interview/speech.ts";
import { studySources } from "../packages/study/src/load.ts";

const { values: flags } = parseArgs({
  options: {
    line: { type: "string" },
    case: { type: "string" },
    generate: { type: "boolean" },
    upload: { type: "boolean" },
    transcribe: { type: "boolean" },
    verify: { type: "boolean" },
    check: { type: "boolean" },
    part: { type: "string" },
    list: { type: "boolean" },
  },
});
const path = "apps/web/src/features/interview/voice.json";
const folder = ".local/interview-voice";
const manifest = existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) : {};
const encoding = {
  model: "elevenlabs/eleven-v4",
  response_format: "pcm",
  hz: 24000,
  codec: "webm/opus",
  bps: 32000,
  lufs: -18,
};
const lines = [];
function collect(group, kind, script) {
  const voice = voices[kind];
  const settings =
    kind === "spoken" ? { ...encoding, response_format: "mp3", hz: undefined } : encoding;
  for (const [key, caption] of Object.entries(script)) {
    const id = `${group}/${key}`;
    const input = pronounce(caption);
    if (!input || /[\\$^{}]/.test(input)) throw new Error(`Check the spoken text for ${id}`);
    const hash = createHash("sha256")
      .update(JSON.stringify({ voice, input, settings }))
      .digest("hex");
    lines.push({ id, hash, voice, input, settings, file: `${folder}/${hash}.webm` });
  }
}
const cases = [],
  lessons = [];
for (const src of studySources({ cases, lessons }))
  if (src.kind === "case" || (!flags.case && src.kind === "lesson")) src.read();
if (flags.case && !cases.some((c) => c.id === flags.case))
  throw new Error("Use an existing case ID.");
for (const item of cases) {
  if (flags.case && flags.case !== item.id) continue;
  collect(item.id, item.kind, {
    ...caseLines(item),
    check: en["interview.say.check"],
    think: en["interview.say.think"],
    close: en["interview.say.close"],
  });
}
if (!flags.case) {
  collect("spoken", "spoken", {
    close: en["interview.say.spokenClose"],
    think: en["interview.say.think"],
  });
  for (const lesson of lessons)
    for (const question of lesson.interview)
      collect(
        `${lesson.id}/${question.id}`,
        "spoken",
        spokenLines({ ...question, ...interviewText(lesson.id, question) }),
      );
}
const unique = [...new Map(lines.map((item) => [item.hash, item])).values()];
const ready = new Map(Object.values(manifest).map((row) => [row.hash, row]));
const missing = unique.filter((item) => !ready.has(item.hash) && !existsSync(item.file));
function cost(items) {
  const chars = items.reduce((count, item) => count + Array.from(item.input).length, 0);
  return { clips: items.length, chars, usd: ((chars * 80) / 1000000).toFixed(5) };
}
console.log({ all: cost(unique), missing: cost(missing) });
if (flags.check) {
  const bad = lines.filter(({ id, hash }) => {
    const row = manifest[id];
    return (
      !row ||
      row.hash !== hash ||
      !(row.duration > 0) ||
      row.caption[0] !== 0 ||
      row.caption[1] !== row.duration
    );
  });
  const stale = flags.case
    ? 0
    : Object.keys(manifest).filter((id) => !lines.some((item) => item.id === id)).length;
  if (bad.length || stale)
    throw new Error(
      `${bad.length} missing or changed lines and ${stale} old lines. Regenerate the manifest and upload the new audio.`,
    );
  console.log(`${lines.length} lines match the manifest.`);
}
if (flags.list) for (const row of unique) console.log(row.id, row.input);
const api = "https://openrouter.ai/api/v1";
const auth = { Authorization: `Bearer ${process.env.OPENROUTER_API_KEY}` };
const publicUrl = (hash) => `https://cdn.cogore.com/voice/${hash}.webm`;
const fail = (item, response) => {
  throw new Error(`${item.id}: HTTP ${response.status}. Check access and retry missing files.`);
};
const ffmpeg = (args) =>
  execFileSync("ffmpeg", ["-nostdin", "-v", "error", "-threads", "1", ...args], {
    maxBuffer: 32 * 1024 * 1024,
  });
function measure(item) {
  const seconds = Number(
    execFileSync("ffprobe", [
      "-v",
      "error",
      "-show_entries",
      "format=duration",
      "-of",
      "csv=p=0",
      item.file,
    ]),
  );
  if (!Number.isFinite(seconds) || seconds < 0.3) throw new Error(`Check the audio for ${item.id}`);
  const duration = Math.round(seconds * 1000);
  return { hash: item.hash, duration, caption: [0, duration] };
}
async function generate(item) {
  const { settings } = item;
  const response = await fetch(`${api}/audio/speech`, {
    method: "POST",
    signal: AbortSignal.timeout(70000),
    headers: { ...auth, "Content-Type": "application/json" },
    body: JSON.stringify({
      model: settings.model,
      voice: item.voice,
      input: item.input,
      response_format: settings.response_format,
    }),
  });
  if (!response.ok) fail(item, response);
  const audio = Buffer.from(await response.arrayBuffer());
  if (
    audio.length < 1000 ||
    (settings.hz && audio.length % 2) ||
    response.headers.get("Content-Type")?.includes("json")
  )
    throw new Error(`Check speech for ${item.id}`);
  const tmp = `${item.file}.tmp`;
  execFileSync(
    "ffmpeg",
    [
      "-nostdin",
      "-y",
      "-v",
      "error",
      ...(settings.hz ? ["-f", "s16le", "-ar", String(settings.hz), "-ac", "1"] : ["-f", "mp3"]),
      "-i",
      "pipe:0",
      "-filter_threads",
      "1",
      "-af",
      `loudnorm=I=${settings.lufs}:TP=-2:LRA=7`,
      "-ar",
      "48000",
      "-ac",
      "1",
      "-c:a",
      "libopus",
      "-b:a",
      String(settings.bps),
      "-application",
      "voip",
      "-f",
      "webm",
      tmp,
    ],
    { input: audio },
  );
  renameSync(tmp, item.file);
  ready.set(item.hash, measure(item));
}
async function publish(item) {
  if (!existsSync(item.file) || existsSync(`${item.file}.sent`)) return;
  const url = `https://api.cloudflare.com/client/v4/accounts/${process.env.CLOUDFLARE_ACCOUNT_ID}/r2/buckets/cogore-public/objects/voice/${item.hash}.webm`;
  const response = await fetch(url, {
    method: "PUT",
    signal: AbortSignal.timeout(20000),
    headers: {
      Authorization: `Bearer ${process.env.CLOUDFLARE_API_TOKEN}`,
      "Content-Type": "audio/webm",
      "Cache-Control": "public, max-age=31536000, immutable",
    },
    body: readFileSync(item.file),
  });
  if (!response.ok) fail(item, response);
  await response.arrayBuffer();
  writeFileSync(`${item.file}.sent`, "");
}
async function verify(item) {
  const response = await fetch(publicUrl(item.hash), {
    method: "HEAD",
    headers: { Origin: "https://cogore.com" },
    signal: AbortSignal.timeout(15000),
  });
  if (!response.ok) fail(item, response);
  if (
    !response.headers.get("content-type")?.includes("audio/webm") ||
    !response.headers.get("cache-control")?.includes("immutable") ||
    !["*", "https://cogore.com"].includes(response.headers.get("access-control-allow-origin"))
  )
    throw new Error(`Check CDN headers for ${item.id}`);
}
async function transcribe(item) {
  const wav = ffmpeg(["-i", item.file, "-ar", "16000", "-ac", "1", "-f", "wav", "pipe:1"]);
  const response = await fetch(`${api}/audio/transcriptions`, {
    method: "POST",
    signal: AbortSignal.timeout(30000),
    headers: { ...auth, "Content-Type": "application/json" },
    body: JSON.stringify({
      model: "elevenlabs/scribe-v2",
      input_audio: { data: wav.toString("base64"), format: "wav" },
    }),
  });
  if (!response.ok) fail(item, response);
  const result = await response.json();
  console.log(item.id, result.text, result.usage?.cost);
}
async function batch(items, worker, limit) {
  const start = Date.now();
  let next = 0,
    errors = 0;
  await Promise.all(
    Array.from({ length: limit }, async () => {
      while (
        next < items.length &&
        errors < 3 &&
        Date.now() - start < (worker === generate ? 40000 : 70000)
      ) {
        const item = items[next++];
        try {
          await worker(item);
        } catch (error) {
          console.error(item.id, error.message);
          errors++;
        }
      }
    }),
  );
  console.log({ processed: next, errors, left: items.length - next });
  if (errors || next < items.length) process.exitCode = 1;
}
if (flags.generate) {
  mkdirSync(folder, { recursive: true });
  const response = await fetch(`${api}/key`, { headers: auth });
  const { data } = await response.json();
  if (!response.ok || !(Number(cost(missing).usd) <= data.limit_remaining && data.limit <= 40))
    throw new Error("Check the project key and credit limit.");
  for (const item of unique)
    if (!ready.has(item.hash) && existsSync(item.file)) ready.set(item.hash, measure(item));
  await batch(missing, generate, 20);
  const current = flags.case ? manifest : {};
  for (const { id, hash } of lines) if (ready.has(hash)) current[id] = ready.get(hash);
  const sorted = Object.fromEntries(Object.entries(current).sort(([a], [b]) => a.localeCompare(b)));
  writeFileSync(`${path}.tmp`, `${JSON.stringify(sorted, null, 2)}\n`);
  renameSync(`${path}.tmp`, path);
}
if (flags.transcribe) {
  if (!flags.case) throw new Error("Select one case for the transcript.");
  await batch(
    unique.filter((item) => !flags.line || item.id.endsWith(`/${flags.line}`)),
    transcribe,
    4,
  );
}
if (flags.upload)
  await batch(
    unique.filter((item) => existsSync(item.file) && !existsSync(`${item.file}.sent`)),
    publish,
    8,
  );
if (flags.verify) {
  const part = Number(flags.part ?? 1);
  const sorted = [...unique].sort((a, b) => a.hash.localeCompare(b.hash));
  const size = 150;
  const items = flags.part ? sorted.slice((part - 1) * size, part * size) : sorted;
  if (!Number.isInteger(part) || part < 1 || !items.length)
    throw new Error("Choose an existing verification part, starting at 1.");
  console.log({ parts: Math.ceil(sorted.length / size), part: flags.part ?? "all" });
  await batch(items, verify, 12);
}
