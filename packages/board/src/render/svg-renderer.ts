import type { BoardRenderer } from "./canvas";
import type { BoardColors, Primitive } from "./scene";
import { sceneGeneration } from "./scene-cache";
import { groundSvg, primitivesSvg } from "./svg";
import { boardTones } from "./tones";

/** Live geometry during worker setup. It needs no graphics context on the input thread. */
export function svgRenderer(): BoardRenderer<SVGSVGElement> {
  const ns = "http://www.w3.org/2000/svg";
  const canvas = document.createElementNS(ns, "svg");
  const background = document.createElementNS(ns, "rect");
  background.setAttribute("width", "100%");
  background.setAttribute("height", "100%");
  const ground = document.createElementNS(ns, "g");
  const group = document.createElementNS(ns, "g");
  canvas.append(background, ground, group);
  let groundKey = "";
  canvas.style.display = "block";
  let retained: Primitive[] | undefined,
    generation = -1,
    stateRevision = -1,
    colors: BoardColors | undefined;
  return {
    canvas,
    resize(width, height) {
      canvas.setAttribute("viewBox", `0 0 ${Math.max(1, width)} ${Math.max(1, height)}`);
      canvas.style.width = `${width}px`;
      canvas.style.height = `${height}px`;
    },
    draw(primitives, camera, mask, _traffic, nextColors, _quality, _sceneTime, states) {
      const next = sceneGeneration(primitives);
      if (
        retained !== primitives ||
        generation !== next ||
        colors !== nextColors ||
        (states?.revision ?? -1) !== stateRevision
      ) {
        // The setup image shows settled state values. Live motion starts with the GPU.
        group.innerHTML = primitivesSvg(primitives, nextColors, states);
        retained = primitives;
        generation = next;
        colors = nextColors;
        stateRevision = states?.revision ?? -1;
      }
      background.setAttribute("fill", mask);
      const dots = nextColors ? boardTones(nextColors).grid : "";
      const key = `${camera.x}:${camera.y}:${camera.zoom}:${dots}`;
      if (key !== groundKey) {
        groundKey = key;
        ground.innerHTML = dots ? groundSvg(camera, dots) : "";
      }
      group.setAttribute("transform", `translate(${camera.x} ${camera.y}) scale(${camera.zoom})`);
    },
    destroy() {
      canvas.remove();
    },
  };
}
