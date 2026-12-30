import { copyText } from "../../lib/clipboard";
import type { Translate } from "../../lib/i18n-core";
import { encode, par, type RecordRun, scoreText } from "./game";

export function address(run: RecordRun) {
  const url = new URL("/train", location.origin);
  url.searchParams.set("r", encode(run));
  return url;
}
export async function share(run: RecordRun, t: Translate) {
  const text = t("train.shareText", { score: scoreText(run.score) });
  const url = address(run).href;
  if (navigator.share) {
    try {
      await navigator.share({ text, url });
      return "";
    } catch (error) {
      if (error instanceof DOMException && error.name === "AbortError") return "";
    }
  }
  try {
    await copyText(`${text} ${url}`);
    return t("train.copied");
  } catch {
    return t("train.copyError");
  }
}

export function download(root: HTMLElement, run: RecordRun, t: Translate) {
  const canvas = document.createElement("canvas");
  canvas.width = 1200;
  canvas.height = 630;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Canvas unavailable");
  const style = getComputedStyle(root);
  const token = (k: string) => style.getPropertyValue(k).trim();
  const ink = token("--silk");
  const mono = token("--font-mono");
  const ui = token("--font-ui");
  ctx.fillStyle = token("--mask");
  ctx.fillRect(0, 0, 1200, 630);
  ctx.fillStyle = ink;
  ctx.font = `650 40px ${ui}`;
  ctx.fillText("cogore", 64, 86);
  ctx.font = `500 26px ${mono}`;
  ctx.textAlign = "right";
  ctx.fillText(address(run).host + address(run).pathname + address(run).search, 1136, 84, 820);
  ctx.textAlign = "left";
  ctx.fillStyle = run.score <= par ? token("--reward-ink") : ink;
  ctx.font = `650 132px ${mono}`;
  ctx.fillText(scoreText(run.score), 60, 280, 440);
  ctx.fillStyle = ink;
  ctx.font = `550 36px ${ui}`;
  ctx.fillText(t("train.score"), 66, 346, 430);
  ctx.font = `450 27px ${ui}`;
  ctx.fillText(t("train.par", { par: scoreText(par) }), 66, 395);
  ctx.strokeStyle = ink;
  ctx.lineWidth = 6;
  ctx.lineJoin = "round";
  ctx.lineCap = "round";
  ctx.beginPath();
  const max = Math.max(4, ...run.curve.map((p) => p[1]));
  for (const [x, y] of run.curve) ctx.lineTo(552 + 580 * x, 155 + (205 * (max - y)) / (max - 1));
  ctx.stroke();
  ctx.fillText(t("train.loss"), 552, 414, 560);
  ctx.font = `500 40px ${mono}`;
  const mid = run.sample.lastIndexOf(" ", 40);
  const cut = mid < 20 ? 32 : mid;
  ctx.fillText(run.sample.slice(0, cut), 64, 511, 1072);
  ctx.fillText(run.sample.slice(cut).trim(), 64, 565, 1072);
  const link = document.createElement("a");
  link.download = `cogore-${scoreText(run.score)}.png`;
  link.href = canvas.toDataURL("image/png");
  link.click();
}
