import { share } from "./kit/share";
import type { task } from "./kit/task";
import type { LabEnv, LabMount } from "./lab";

const lives = import.meta.glob<{ mount: LabMount }>("./*/live.ts");
const calmQuery = matchMedia("(prefers-reduced-motion: reduce)");
const observed = new WeakSet<Element>();

/** A motion change must not reset a learner's work. */
const motionChanged = () => document.dispatchEvent(new Event("lab:motion"));
calmQuery.addEventListener("change", motionChanged);
new MutationObserver(motionChanged).observe(document.documentElement, {
  attributeFilter: ["data-reduced-motion"],
});

export function startLabs(root: ParentNode = document, enable?: typeof task) {
  const observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries)
        if (entry.isIntersecting) {
          observer.unobserve(entry.target);
          void start(entry.target as HTMLElement, enable);
        }
    },
    { rootMargin: "400px" },
  );
  for (const stage of root.querySelectorAll<HTMLElement>("[data-lab]")) {
    if (observed.has(stage)) continue;
    observed.add(stage);
    observer.observe(stage);
  }
}

async function start(stage: HTMLElement, enable?: typeof task) {
  const id = stage.dataset.lab;
  const load = lives[`./${id}/live.ts`];
  if (!id || !load) return;
  const { mount } = await load();
  if (!stage.isConnected) return;
  const still = [...stage.childNodes];
  const control = new AbortController();
  const env: LabEnv = {
    get calm() {
      return calmQuery.matches || document.documentElement.dataset.reducedMotion === "true";
    },
    signal: control.signal,
  };
  stage.replaceChildren();
  try {
    const stop = mount(stage, env);
    share(stage, env, id);
    enable?.(stage, env, id);
    stage.dataset.live = "";
    window.addEventListener(
      "pagehide",
      (event) => {
        if (event.persisted) return;
        control.abort();
        stop();
      },
      { signal: env.signal },
    );
  } catch (error) {
    control.abort();
    stage.replaceChildren(...still);
    throw error;
  }
}
