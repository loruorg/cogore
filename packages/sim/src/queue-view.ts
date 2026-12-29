import { type LevelSpec, type WorkQueueAnyView, WorkQueueAnyViewSchema } from "@cogore/schema";
import * as v from "valibot";

const MAX_QUEUE_BYTES = 32 * 1024 * 1024;
function withinByteLimit(text: string): boolean {
  if (text.length > MAX_QUEUE_BYTES) return false;
  let bytes = 0;
  for (let index = 0; index < text.length; index++) {
    const code = text.charCodeAt(index);
    if (code < 0x80) bytes++;
    else if (code < 0x800) bytes += 2;
    else if (
      code >= 0xd800 &&
      code <= 0xdbff &&
      text.charCodeAt(index + 1) >= 0xdc00 &&
      text.charCodeAt(index + 1) <= 0xdfff
    ) {
      bytes += 4;
      index++;
    } else bytes += 3;
    if (bytes > MAX_QUEUE_BYTES) return false;
  }
  return true;
}
/** The loaded source selects the result type. A result cannot select a model. */
export function readQueueView(encoded: string, level: LevelSpec): WorkQueueAnyView {
  const source = level.lab?.kind === "workQueue" ? level.lab.source : undefined;
  const expected =
    source?.schema === 1 ? "work-queue/1" : source?.schema === 2 ? "work-queue/2" : null;
  if (!expected || !withinByteLimit(encoded)) throw new Error("Invalid work queue result.");
  const view = v.parse(WorkQueueAnyViewSchema, JSON.parse(encoded)) as WorkQueueAnyView;
  if (view.result.modelVersion !== expected)
    throw new Error("The queue result model does not match its source.");
  return view;
}
