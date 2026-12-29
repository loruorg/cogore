import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

/**
 * The text of the training game. Its first line is for training, its second for validation.
 * It is a fixed copy of lesson sentences: a change would make every shared score invalid.
 */
const sha256 = "b72b2841131383c88e82fa2da498bb2c7db65a74e7f34ab88fa821aa44b78650";

export function corpus() {
  const text = readFileSync(new URL("./train-text.txt", import.meta.url), "utf8");
  if (createHash("sha256").update(text).digest("hex") !== sha256)
    throw new Error("Restore packages/study/train-text.txt. A change makes shared scores invalid.");
  return text;
}
