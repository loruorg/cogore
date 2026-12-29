import { faults } from "./incidents";
import { bestLoss, duration, frame, metrics, type Run } from "./model";
import { dollars, percent, type Text } from "./words";

function colors() {
  const css = getComputedStyle(document.documentElement);
  const read = (key: string) => css.getPropertyValue(`--${key}`).trim();
  return {
    ink: read("silk"),
    muted: read("silk-muted"),
    hot: read("hot"),
    base: read("mask"),
    mono: read("font-mono"),
    font: read("font-ui"),
  };
}
export const extent = (minute: number) =>
  Math.min(duration, Math.max(1440, Math.ceil(minute / 1440) * 1440));

export function drawPlot(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  run: Run,
  minute: number,
  preview = false,
  cursor?: number,
) {
  const { ink, muted, hot, base } = colors();
  const end = extent(minute);
  const x = (m: number) => 8 + ((w - 16) * m) / end;
  const loss = (m: number) => (preview ? metrics(run.plan, 10 * m, m).loss : frame(run, m).loss);
  const low = Math.min(3.5, loss(minute) - 0.07);
  const y = (v: number) => 8 + ((h - 16) * (4.15 - v)) / (4.15 - low);
  ctx.save();
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.lineWidth = 1;
  ctx.strokeStyle = muted;
  ctx.setLineDash([1, 6]);
  ctx.beginPath();
  for (let i = 0; i <= 7; i++) {
    ctx.moveTo(x((i * end) / 7), 8);
    ctx.lineTo(x((i * end) / 7), h - 8);
  }
  ctx.stroke();
  ctx.setLineDash(preview ? [6, 6] : []);
  ctx.strokeStyle = ink;
  ctx.lineWidth = 3;
  ctx.beginPath();
  const points = new Set<number>([0, minute]);
  for (let m = 0; m < minute; m += Math.ceil(end / 160)) points.add(m);
  if (!preview)
    for (const s of run.spans)
      if (s.start > 0 && s.start <= minute) {
        points.add(s.start - 1);
        points.add(s.start);
      }
  for (const m of [...points].sort((a, b) => a - b)) ctx.lineTo(x(m), y(loss(m)));
  ctx.stroke();
  ctx.setLineDash([]);
  ctx.fillStyle = ink;
  ctx.beginPath();
  ctx.arc(x(minute), y(loss(minute)), 5, 0, Math.PI * 2);
  ctx.fill();
  if (!preview) {
    const samples = frame(run, minute).samples;
    if (samples) {
      const px = x(minute);
      ctx.strokeStyle = hot;
      ctx.beginPath();
      ctx.moveTo(px, y(samples.train));
      ctx.lineTo(px, y(samples.valid));
      ctx.stroke();
      ctx.fillStyle = hot;
      ctx.beginPath();
      ctx.arc(px, y(samples.valid), 5, 0, Math.PI * 2);
      ctx.fill();
    }
    const wide = h >= 180;
    const small = w < 420;
    const cross = small ? 2.5 : 4;
    for (const e of run.events) {
      if (e.at > minute) break;
      const px = x(e.at);
      const py = y(loss(e.at));
      const trip = e.kind === "trip";
      const missed = trip || e.action !== faults[e.cause].repair;
      const color = missed ? hot : ink;
      const cy = wide ? (trip ? 18 : 52) : py;
      ctx.lineWidth = 1;
      ctx.strokeStyle = muted;
      if (wide) {
        ctx.beginPath();
        ctx.moveTo(px, cy);
        ctx.lineTo(px, py);
        ctx.stroke();
      }
      ctx.beginPath();
      ctx.strokeStyle = color;
      ctx.lineWidth = small ? 2 : 2.5;
      if (trip) {
        ctx.moveTo(px - cross, cy - cross);
        ctx.lineTo(px + cross, cy + cross);
        ctx.moveTo(px - cross, cy + cross);
        ctx.lineTo(px + cross, cy - cross);
      } else {
        ctx.fillStyle = base;
        ctx.arc(px, cy, small ? 3 : wide ? 6 : 4, 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.stroke();
    }
    if (cursor !== undefined) {
      ctx.lineWidth = 2;
      ctx.strokeStyle = ink;
      ctx.beginPath();
      ctx.moveTo(x(cursor), 0);
      ctx.lineTo(x(cursor), h);
      ctx.stroke();
    }
  }
  ctx.restore();
}

export function plot(
  canvas: HTMLCanvasElement,
  run: Run,
  minute: number,
  preview: boolean,
  cursor?: number,
) {
  const w = canvas.clientWidth,
    h = canvas.clientHeight,
    dpr = Math.min(devicePixelRatio, 2);
  if (!w || !h) return;
  const width = Math.round(w * dpr),
    height = Math.round(h * dpr);
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width;
    canvas.height = height;
  }
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, w, h);
  drawPlot(ctx, w, h, run, minute, preview, cursor);
}

export function saveCard(run: Run, t: Text) {
  const canvas = document.createElement("canvas");
  canvas.width = 1200;
  canvas.height = 630;
  const ctx = canvas.getContext("2d");
  if (!ctx) return false;
  const { ink, muted, base, font, mono } = colors();
  ctx.fillStyle = base;
  ctx.fillRect(0, 0, 1200, 630);
  ctx.fillStyle = ink;
  ctx.font = `650 48px ${font}`;
  ctx.fillText(t("run.brand"), 54, 81, 1060);
  const m = frame(run, duration);
  const scores = [
    [t("run.final"), m.loss.toFixed(3)],
    [t("run.useful"), `${percent(m.share)}%`],
    [t("run.waste"), dollars(t, m.wasted)],
    [t("run.best"), bestLoss(run.seed).toFixed(3)],
  ];
  scores.forEach(([label, value], i) => {
    const x = [54, 268, 550, 925][i];
    ctx.fillStyle = muted;
    ctx.font = `500 24px ${font}`;
    ctx.fillText(label, x, 150);
    ctx.fillStyle = ink;
    ctx.font = `600 36px ${mono}`;
    ctx.fillText(value, x, 199);
  });
  ctx.save();
  ctx.translate(50, 236);
  drawPlot(ctx, 1100, 280, run, duration);
  ctx.restore();
  ctx.font = `500 24px ${font}`;
  ctx.fillStyle = muted;
  ctx.fillText(t("run.legend"), 54, 578, 844);
  ctx.fillStyle = ink;
  ctx.fillText("cogore.com/run", 924, 578);
  const link = document.createElement("a");
  link.download = `cogore-run-${run.seed}.png`;
  link.href = canvas.toDataURL("image/png");
  link.click();
  return true;
}
