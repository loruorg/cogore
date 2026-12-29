import type { LabEnv } from "../lab";

/** The theme colors of the page, for canvas and WebGL. SVG and HTML use the CSS tokens. */
export function ink(element: Element) {
  const style = getComputedStyle(element);
  const token = (name: string) => style.getPropertyValue(name).trim();
  return {
    ground: token("--mask"),
    raised: token("--mask-raised"),
    line: token("--copper"),
    text: token("--silk"),
    muted: token("--silk-muted"),
    signal: token("--signal"),
    ok: token("--ok"),
    warn: token("--warn"),
    hot: token("--hot"),
  };
}

/** A sharp canvas that follows the size of its box and the theme. `draw` gets CSS pixels. */
export function canvas(
  stage: HTMLElement,
  env: LabEnv,
  label: string,
  resized: (width: number, height: number) => void,
) {
  const element = document.createElement("canvas");
  element.setAttribute("role", "img");
  element.setAttribute("aria-label", label);
  element.className = "lab-canvas";
  stage.append(element);
  const context = element.getContext("2d");
  if (!context) throw new Error("A 2D canvas is not available.");
  const fit = () => {
    const { width, height } = element.getBoundingClientRect();
    const scale = Math.min(2, devicePixelRatio || 1);
    element.width = Math.round(width * scale);
    element.height = Math.round(height * scale);
    context.setTransform(scale, 0, 0, scale, 0, 0);
    resized(width, height);
  };
  const observer = new ResizeObserver(fit);
  observer.observe(element);
  // A theme change needs a new drawing: the canvas holds pixels, not tokens.
  const themes = new MutationObserver(fit);
  themes.observe(document.documentElement, { attributeFilter: ["data-theme"] });
  matchMedia("(prefers-color-scheme: light)").addEventListener("change", fit, {
    signal: env.signal,
  });
  env.signal.addEventListener("abort", () => {
    observer.disconnect();
    themes.disconnect();
  });
  return { element, context };
}
