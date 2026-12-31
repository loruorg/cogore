import { reducedMotion } from "../../state/motion";
import {
  banks,
  beat,
  failures,
  glow,
  held,
  high,
  node,
  nodeCount,
  place,
  rest,
  rowTop,
  spine,
  wide,
} from "./grid";
import { active, type Setup, setups, standard } from "./model";

export function readPlan(form: HTMLFormElement) {
  const data = new FormData(form);
  return (
    setups.find(
      (p) =>
        p.interval === Number(data.get("interval")) &&
        p.peak === Number(data.get("peak")) &&
        p.spares === Number(data.get("spares")),
    ) ?? standard
  );
}

const nodes = Array.from({ length: nodeCount }, (_, index) => place(index));
const tones = 24;
/** The seconds of one failure on the home page, from the moment that the node stops. */
const spareMoves = 1.1;
const spareLands = 1.95;
const repaired = 3.6;
const spareReturns = 5.2;
const steps = 4;

const ease = (p: number) => (p < 0.5 ? 4 * p ** 3 : 1 - (2 - 2 * p) ** 3 / 2);
const part = (at: number, from: number, to: number) =>
  Math.min(1, Math.max(0, (at - from) / (to - from)));

function shape(height: number, grow = 0) {
  const path = new Path2D();
  path.roundRect(
    -node.width / 2 - grow,
    -node.height / 2 - grow,
    node.width + 2 * grow,
    height + 2 * grow,
    node.radius + grow,
  );
  return path;
}

/** `story`: a node fails from time to time, and a spare node takes its place. */
export function cluster(root: HTMLElement, story = false) {
  const box = root.querySelector<HTMLElement>(".run-cluster");
  const canvas = box?.querySelector("canvas");
  const ctx = canvas?.getContext("2d");
  let plan = standard;
  let flow = 0;
  let hot = 0;
  let shown = false;
  let frame = 0;
  let last = 0;
  /** Seconds in the present training step. */
  let step = held;
  /** Seconds since the failure of the home page story, and its number. */
  let since = 0;
  let turn = 0;

  const body = shape(node.height);
  const face = shape(node.face);
  const gap = shape(node.height, 3);
  const ring = shape(node.height, -4);
  let ink: string[] = [];
  let ground = "";
  let red = "";
  let redEdge = "";
  const colors = () => {
    if (!box) return;
    const style = getComputedStyle(box);
    const silk = style.getPropertyValue("--silk");
    ground = style.getPropertyValue("--ground");
    red = style.getPropertyValue("--hot");
    redEdge = `color-mix(in srgb, ${red} 55%, ${ground})`;
    ink = Array.from(
      { length: tones + 1 },
      (_, i) => `color-mix(in srgb, ${silk} ${(100 * i) / tones}%, ${ground})`,
    );
  };
  const tone = (light: number) => ink[Math.round(light * tones)] ?? "";

  function draw() {
    if (!canvas || !ctx) return;
    const scale = canvas.width / wide;
    ctx.setTransform(scale, 0, 0, scale, 0, 0);
    ctx.clearRect(0, 0, wide, high);
    const put = (x: number, y: number, size: number, light: number) => {
      ctx.setTransform(scale * size, 0, 0, scale * size, scale * x, scale * y);
      ctx.fillStyle = tone(light * 0.55);
      ctx.fill(body);
      ctx.fillStyle = tone(light);
      ctx.fill(face);
    };
    // A large node at the rim moves in, so that the canvas does not cut it.
    const center = (index: number, size = 1) => {
      const at = nodes[index] ?? nodes[0];
      const halfWide = (size * node.width) / 2;
      const halfHigh = (size * node.height) / 2;
      return {
        x: Math.min(wide - halfWide, Math.max(halfWide, at.x + node.width / 2)),
        y: Math.min(high - halfHigh, Math.max(halfHigh, at.y + node.height / 2)),
      };
    };
    const working = active(plan) / 8;
    const failed = story ? (failures[turn % failures.length] ?? 0) : hot - 1;
    const spare = plan.spares > 0;
    const stopped = story && since < (spare ? spareLands : repaired);
    const fade = stopped ? Math.exp(-since / 0.45) : 1;
    const light = (far: number) => rest + (1 - rest) * glow(far, step) * fade;

    ctx.fillStyle = tone(light(0.5) * 0.6);
    for (let row = 0; row < 8; row++)
      ctx.fillRect(banks[0], rowTop(row) + node.face / 2 - 2, banks[1] - banks[0], 4);
    const height = rowTop(7) - rowTop(0);
    for (const [size, level] of [
      [node.height, light(0) * 0.55],
      [node.face, light(0)],
    ] as const) {
      ctx.fillStyle = tone(level);
      ctx.beginPath();
      ctx.roundRect(spine.x, rowTop(0), spine.width, height + size, node.radius);
      ctx.fill();
    }

    nodes.forEach(({ far }, index) => {
      const { x, y } = center(index);
      if (index >= working) {
        const back = index === nodeCount - 1 && story && since > spareMoves;
        const size = back ? ease(part(since, spareReturns, spareReturns + 0.4)) : 1;
        if (!size) return;
        ctx.setTransform(scale * size, 0, 0, scale * size, scale * x, scale * y);
        ctx.fillStyle = tone(rest * 1.3);
        ctx.fill(body);
        ctx.fillStyle = ground;
        ctx.fill(ring);
        return;
      }
      if (index === failed && (!story || stopped)) return;
      // The node that took over is bright until the next exchange reaches it.
      const fresh = story && index === failed ? Math.exp(-(since - spareLands) / 0.9) : 0;
      put(x, y, 1, Math.max(light(far), Math.min(1, fresh)));
    });

    if (failed < 0 || (story && !stopped)) return;
    const landing = spare && story ? part(since, spareMoves, spareLands) : 0;
    const pop = story ? 1.3 + 0.14 * Math.exp(-since * 7) * Math.sin(since * 22) : 1.3;
    const size = story
      ? pop * (spare ? 1 - ease(part(landing, 0.72, 1)) : 1 - part(since, repaired - 0.2, repaired))
      : 1.3;
    if (size > 0) {
      const { x, y } = center(failed, size);
      ctx.setTransform(scale * size, 0, 0, scale * size, scale * x, scale * y);
      ctx.fillStyle = ground;
      ctx.fill(gap);
      ctx.fillStyle = redEdge;
      ctx.fill(body);
      ctx.fillStyle = red;
      ctx.fill(face);
      ctx.strokeStyle = ground;
      ctx.lineWidth = 4.5;
      ctx.lineCap = "round";
      ctx.beginPath();
      ctx.moveTo(0, -10.5);
      ctx.lineTo(0, -3);
      ctx.moveTo(0, 4.5);
      ctx.lineTo(0, 4.6);
      ctx.stroke();
    }
    if (!landing) return;
    const from = center(nodeCount - 1);
    const to = center(failed);
    const p = ease(landing);
    const lift = Math.sin(Math.PI * p);
    const x = from.x + (to.x - from.x) * p;
    const y = from.y + (to.y - from.y) * p - 16 * lift;
    const large = 1 + 0.35 * lift;
    ctx.setTransform(scale * large, 0, 0, scale * large, scale * x, scale * y);
    ctx.fillStyle = ground;
    ctx.fill(gap);
    put(x, y, large, 1);
  }

  const moving = () => shown && !document.hidden && flow > 0 && !reducedMotion.value;
  function tick(now: number) {
    frame = 0;
    if (!moving()) {
      last = 0;
      return;
    }
    // 30 pictures a second are enough for light that moves this slowly.
    if (now - last >= 30) {
      const passed = last ? Math.min(0.1, (now - last) / 1000) : 0;
      last = now;
      if (story) {
        since += passed;
        const start = plan.spares ? spareLands + 0.25 : repaired + 0.25;
        step = since < start ? held + since : (since - start) % beat;
        if (since >= start + (steps - 1) * beat + held) {
          since = 0;
          step = held;
          turn++;
        }
      } else step = (step + (passed * flow) / 10) % beat;
      draw();
    }
    frame = requestAnimationFrame(tick);
  }
  const wake = () => {
    if (!frame && moving()) frame = requestAnimationFrame(tick);
  };
  const redraw = () => {
    colors();
    if (reducedMotion.value) {
      since = 0;
      step = held;
    }
    draw();
    wake();
  };

  if (box && canvas && ctx) {
    new IntersectionObserver(([entry]) => {
      shown = entry?.isIntersecting ?? false;
      wake();
    }).observe(canvas);
    new ResizeObserver(([entry]) => {
      const width = Math.round((entry?.contentRect.width ?? 0) * Math.min(2, devicePixelRatio));
      if (!width || width === canvas.width) return;
      canvas.width = width;
      canvas.height = Math.round((width * high) / wide);
      draw();
    }).observe(box);
    document.addEventListener("visibilitychange", wake);
    document.addEventListener("cogore:appearance", redraw);
    matchMedia("(prefers-color-scheme: light)").addEventListener("change", redraw);
    reducedMotion.subscribe(redraw);
    // From here the canvas has the whole picture, so the still behind it goes.
    box.dataset.drawn = "";
  }
  return {
    show(next: Setup, failed: number, speed: number) {
      if (next.spares !== plan.spares) {
        // A new number of spare nodes shows at once what it does in a failure.
        since = 0;
        step = held;
      }
      const same = next === plan && failed === hot;
      plan = next;
      hot = failed;
      flow = speed;
      if (!same) draw();
      wake();
    },
  };
}
