import type { Camera } from "../model/board";
import type { BoardColors } from "./scene";
import { PULSE_FLOATS, type Traffic } from "./traffic";

export function drawCanvasTraffic(
  ctx: CanvasRenderingContext2D,
  traffic: Traffic,
  camera: Camera,
  colors: BoardColors,
  density = 1,
  streamThreshold = 1,
) {
  traffic.streams.update(traffic, camera.zoom, streamThreshold);
  const [ox, oy, ow, oh] = traffic.occluder;
  ctx.save();
  if (ow > 0) {
    // Traffic hides under a lifted placement ghost.
    ctx.beginPath();
    ctx.rect(-1e6, -1e6, 2e6, 2e6);
    ctx.rect(ox, oy, ow, oh);
    ctx.clip("evenodd");
  }
  // Streams first, so the sparse marks stay readable on top. A stream is a row of moving dots.
  for (let link = 0; link < traffic.traces.count; link++) {
    const at = link * 4,
      blend = traffic.streams.blend(link, traffic.now);
    const load = traffic.streamData[at + 1] ?? 0;
    if (!traffic.traces.data[at + 3] || blend <= 0 || load <= 0) continue;
    const first = traffic.traces.data[at] ?? 0,
      count = traffic.traces.data[at + 1] ?? 0;
    if (count < 2) continue;
    const overview = (traffic.streams.data[at + 3] ?? 0) === 0;
    const spacing =
      (overview ? 16 - 10 * Math.min(1, load) : 28 - 21 * Math.min(1, load)) / camera.zoom;
    ctx.globalAlpha = blend * (0.75 + 0.25 * Math.min(1, load));
    ctx.lineWidth = (overview ? 2.6 : 3.8) / camera.zoom;
    ctx.lineCap = "round";
    ctx.strokeStyle = colors.signal;
    ctx.beginPath();
    for (let point = 0; point < count; point++) {
      const x = traffic.traces.data[(first + point) * 4] ?? 0;
      const y = traffic.traces.data[(first + point) * 4 + 1] ?? 0;
      if (point) ctx.lineTo(x, y);
      else ctx.moveTo(x, y);
    }
    ctx.setLineDash([0.001, spacing]);
    // The dots always move at the measured T(latency).
    ctx.lineDashOffset =
      (-traffic.now * (traffic.traces.data[at + 2] ?? 0)) /
      Math.max(1, traffic.streamData[at + 3] ?? 1);
    ctx.stroke();
  }
  ctx.globalAlpha = 1;
  ctx.setLineDash([]);
  // The camera transform is already set. Marks compose with it without save and restore.
  const base = ctx.getTransform();
  const data = traffic.data;
  for (let i = 0; i < traffic.count; i++) {
    if (density < 1 && i & 2) continue;
    const at = i * PULSE_FLOATS,
      link = data[at] ?? 0,
      start = data[at + 1] ?? 0,
      duration = data[at + 2] ?? 1;
    if (
      traffic.now < start ||
      traffic.now >= (data[at + 8] ?? 0) ||
      !traffic.traces.data[link * 4 + 3]
    )
      continue;
    const removed = (traffic.streams.data[link * 4 + 3] ?? 0) < -0.5;
    const opacity =
      (data[at + 10] ?? 0) > 0.5 && !removed ? 1 : 1 - traffic.streams.blend(link, traffic.now);
    if (opacity <= 0) continue;
    const kind = data[at + 4],
      outcome = data[at + 5],
      dir = data[at + 6],
      turn = data[at + 7] ?? 1;
    let progress = (traffic.now - start) / duration,
      back = dir === 1;
    if (outcome === 1 && progress > turn) {
      progress = 2 * turn - progress;
      back = true;
    }
    let fraction = Math.min(progress, turn);
    if (dir === 1) fraction = 1 - fraction;
    const point = traffic.traces.at(link, fraction),
      lane = (back ? -2.5 : 2.5) / camera.zoom;
    let size = (data[at + 3] ?? 1) / camera.zoom;
    if (outcome === 3 || outcome === 2)
      size *= 1 - Math.max(0, Math.min(1, (traffic.now - start - duration * turn) / 240));
    const angle = Math.atan2(point.dy, point.dx) + (back ? Math.PI : 0);
    const cos = Math.cos(angle) * size * base.a,
      sin = Math.sin(angle) * size * base.a;
    ctx.globalAlpha = opacity;
    ctx.setTransform(
      cos,
      sin,
      -sin,
      cos,
      base.a * (point.x - point.dy * lane) + base.e,
      base.d * (point.y + point.dx * lane) + base.f,
    );
    const near = (turn - progress) * (traffic.traces.data[link * 4 + 2] ?? 0) * camera.zoom <= 36;
    ctx.fillStyle =
      outcome === 3 || (outcome === 2 && near)
        ? colors.hot
        : outcome === 1
          ? colors.warn
          : colors.signal;
    if (kind === 4) {
      for (let dot = -2; dot <= 0; dot++) {
        ctx.beginPath();
        ctx.arc(dot * 5, 0, 1.5, 0, Math.PI * 2);
        ctx.fill();
      }
    } else {
      // A dot with a short soft trail behind it. A write is a ring.
      ctx.globalAlpha = opacity * 0.35;
      ctx.beginPath();
      ctx.moveTo(-15, -0.6);
      ctx.lineTo(0, -1.8);
      ctx.lineTo(0, 1.8);
      ctx.lineTo(-15, 0.6);
      ctx.closePath();
      ctx.fill();
      ctx.globalAlpha = opacity;
      ctx.beginPath();
      ctx.arc(0, 0, kind === 1 ? 2.7 : 2.2, 0, Math.PI * 2);
      if (kind === 1) {
        ctx.strokeStyle = ctx.fillStyle;
        ctx.lineWidth = 1.6;
        ctx.stroke();
      } else ctx.fill();
    }
  }
  ctx.setTransform(base);
  ctx.globalAlpha = 1;
  ctx.restore();
}
