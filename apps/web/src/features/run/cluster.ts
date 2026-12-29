import { reducedMotion } from "../../state/motion";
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

export function cluster(root: HTMLElement) {
  const canvas = root.querySelector<HTMLCanvasElement>(".run-cluster canvas");
  const ctx = canvas?.getContext("2d");
  const nodes = root.querySelectorAll<SVGUseElement>("[data-node]");
  let flow = 0,
    hot = 0,
    standby = -1;
  let shown = false,
    live = false,
    clock = 0,
    phase = 0,
    until = 0;
  const ink = () => getComputedStyle(root).getPropertyValue("--signal");
  let color = ink();
  const draw = () => {
    if (!ctx) return;
    ctx.clearRect(0, 0, 720, 296);
    ctx.fillStyle = color;
    for (let i = 0; i < 8; i++) {
      const y = 20 + 36 * i;
      for (const sign of [-1, 1]) {
        const x = (phase + i * 59 + sign * 21 + 310) % 310;
        if (x < 300) {
          ctx.beginPath();
          ctx.arc(360 + sign * (332 - x), y + 15, 3.5, 0, Math.PI * 2);
          ctx.fill();
        }
      }
    }
    if (hot) {
      const i = hot - 1;
      const x = 19 + (i % 16) * 38 + (i % 16 > 7 ? 112 : 0),
        y = 20 + Math.floor(i / 16) * 36;
      ctx.fillStyle = getComputedStyle(root).getPropertyValue("--hot");
      ctx.beginPath();
      ctx.arc(x, y, 16, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = getComputedStyle(root).getPropertyValue("--mask");
      ctx.fillRect(x - 2, y - 10, 4, 12);
      ctx.fillRect(x - 2, y + 5, 4, 4);
    }
  };
  const tick = () => {
    clearTimeout(clock);
    if (!shown || document.hidden) return;
    draw();
    if (flow && !reducedMotion.value && (live || performance.now() < until)) {
      phase = (phase + flow) % 310;
      clock = window.setTimeout(tick, 80);
    }
  };
  if (canvas)
    new IntersectionObserver(([entry]) => {
      shown = entry.isIntersecting;
      tick();
    }).observe(canvas);
  document.addEventListener("visibilitychange", tick);
  document.addEventListener("cogore:appearance", () => {
    color = ink();
    tick();
  });
  reducedMotion.subscribe(tick);
  return {
    show(plan: Setup, node: number, speed: number, playing = false) {
      if (standby !== plan.spares) {
        standby = plan.spares;
        nodes.forEach((n, i) => {
          n.classList.toggle("is-spare", i >= active(plan) / 8);
        });
      }
      if (!playing) until = performance.now() + 4800;
      if (flow === speed && node === hot && playing === live && playing) return;
      live = playing;
      flow = speed;
      hot = node;
      tick();
    },
  };
}
