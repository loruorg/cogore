import { surface } from "../kit/diagram";
import { h } from "../kit/dom";
import { loop } from "../kit/motion";
import { between, bind, challenge, fields, flag } from "../kit/state";
import type { LabMount } from "../lab";
import { fabric, rails } from "./model";
import { view } from "./still";
export const settings = challenge(fields(between(0, 15), flag), ([, cut], met) => cut && met);

export const mount: LabMount = (stage, env) => {
  let routes = 8,
    cut = false;
  let movers: ((t: number) => void)[] = [];
  bind(
    stage,
    settings,
    () => [routes, cut],
    (v) => {
      [routes, cut] = v;
    },
  );
  const { panel, dials, motion, stop } = surface(stage, env, ({ x, y }, _, down) => {
    if (!down) return;
    if (x >= 92 && x <= 140 && y < 93) fail();
    else flip(y < 68 ? 0 : y < 118 ? 1 : y < 168 ? 2 : 3);
  });
  const flip = (i: number) => {
    routes ^= 1 << i;
    draw();
  };
  const fail = () => {
    cut = !cut;
    draw();
  };
  const keys = Array.from({ length: 4 }, (_, i) =>
    h("button", { type: "button", "data-sound": "connect", onclick: () => flip(i) }),
  );
  const link = h("button", { type: "button", onclick: fail });
  const draw = () => {
    panel.innerHTML = view(routes, cut);
    link.dataset.sound = cut ? "cut" : "connect";
    link.textContent = cut ? "Repair link" : "Cut link";
    const { paths } = fabric(routes, cut);
    movers = [];
    paths.forEach(({ leaf, spine, rate }, i) => {
      const key = keys[i];
      if (key) {
        key.textContent = `${i + 1} → ${spine ? "B" : "A"}`;
        key.setAttribute(
          "aria-label",
          `Switch flow ${i + 1} from ${spine ? "B" : "A"}, ${rate} GB/s`,
        );
      }
      const dot = panel.querySelector<SVGElement>(`[data-flow="${i}"]`);
      if (!dot) return;
      const y = 42 + (i % 2) * 52 + leaf * 100,
        ly = 68 + leaf * 100,
        sy = 77 + spine * 82;
      const points = [
        [18, y],
        [73, ly],
        [160, sy],
        [247, ly],
        [302, y],
      ] as const;
      movers.push((t) => {
        const z = ((t * rate) / 25 + i * 0.9) % 4,
          j = Math.floor(z),
          a = points[j],
          b = points[j + 1];
        if (a && b)
          dot.style.transform = `translate(${a[0] + (b[0] - a[0]) * (z - j)}px,${a[1] + (b[1] - a[1]) * (z - j)}px)`;
      });
    });
  };
  dials.append(
    h("div", { class: "lab-fabric-paths-flows" }, ...keys),
    h(
      "div",
      { class: "lab-fabric-paths-actions" },
      h(
        "button",
        {
          type: "button",
          onclick: () => {
            routes = rails;
            draw();
          },
        },
        "Use rails",
      ),
      link,
    ),
  );
  draw();
  if (!env.calm)
    loop(stage, motion, (_, t) => {
      for (const move of movers) move(t);
    });
  return stop;
};
