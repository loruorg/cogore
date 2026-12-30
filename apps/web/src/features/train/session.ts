import { feedback } from "../../lib/feedback";
import { flowSound } from "../../lib/flow-sound";
import type { Translate } from "../../lib/i18n-core";
import {
  type Command,
  type Config,
  type Notice,
  type Point,
  par,
  plan,
  type RecordRun,
  scoreText,
  type Tick,
} from "./game";
import { draw } from "./graph";
import { best, dailyReward, readRuns, remember, save } from "./history";
import type { Sample } from "./vocabulary";

export function element<T extends Element = HTMLElement>(root: ParentNode, selector: string) {
  const found = root.querySelector<T>(selector);
  if (!found) throw new Error(`Missing training control ${selector}`);
  return found;
}

interface Controls {
  settings: () => Config | null;
  lock?: (locked: boolean) => void;
  begin?: () => void;
  diverged?: (steps: number) => void;
  paused?: (value: boolean) => void;
  show?: (sample: Sample) => void;
  progress?: (tick: Tick) => void;
  finish?: (run: RecordRun, prior: RecordRun[]) => void;
  output?: (sample: Sample) => void;
}
export function session(root: HTMLElement, t: Translate, hooks: Controls) {
  const main = element<HTMLButtonElement>(root, "[data-start]");
  const stop = element<HTMLButtonElement>(root, "[data-stop]");
  const status = element(root, "[data-status]");
  const value = element(root, "[data-value]");
  const label = element(root, "[data-label]");
  const sample = element(root, "[data-sample]");
  const notice = element(root, "[data-notice]");
  let mode: "ready" | "running" | "paused" = "ready";
  const spawn = () => new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
  let warm: Worker | undefined;
  let worker: Worker | undefined;
  let previewId = 0;
  const show = (data: Sample) => {
    if (hooks.show) hooks.show(data);
    else sample.textContent = data.text;
  };
  function preview(config: Config) {
    if (mode !== "ready") return;
    worker?.terminate();
    worker = undefined;
    const reset = () => {
      warm?.terminate();
      warm = undefined;
    };
    try {
      warm ??= spawn();
      warm.onerror = reset;
      warm.onmessage = ({ data }: MessageEvent<Notice>) => {
        if (data.kind === "preview" && data.id === previewId) show(data.sample);
        else if (data.kind === "error") reset();
      };
      const command: Command = { kind: "preview", config, id: ++previewId };
      warm.postMessage(command);
    } catch {
      // Start reports a failure only if the learner still cannot load the worker.
      reset();
    }
  }
  const speech = document.createElement("span");
  speech.className = "sr-only";
  speech.setAttribute("role", "status");
  root.append(speech);
  let runs = readRuns();
  const running = t(hooks.show ? "train.bright" : "train.running");
  const post = (data: Command) => worker?.postMessage(data);
  function end(message: string, retain = false) {
    mode = "ready";
    if (!retain) {
      worker?.terminate();
      worker = undefined;
    }
    status.textContent = message;
    main.disabled = false;
    main.textContent = t("train.retry");
    stop.hidden = true;
    hooks.lock?.(false);
  }
  const fail = () => end(t("train.failure"));
  function start(config: Config) {
    worker?.terminate();
    const reference = best(runs);
    const previous = reference ? [reference.curve] : [];
    const curve: Point[] = [];
    const { steps } = plan(config);
    const reduce =
      matchMedia("(prefers-reduced-motion: reduce)").matches ||
      document.documentElement.dataset.reducedMotion === "true";
    let last = -1;
    const flow = flowSound();
    mode = "running";
    feedback("run");
    hooks.begin?.();
    hooks.lock?.(true);
    delete root.dataset.outcome;
    stop.hidden = false;
    main.textContent = t("train.pause");
    status.textContent = t("train.loading");
    notice.textContent = "";
    label.textContent = t("train.loss");
    value.textContent = "…";
    let lastLine: string | undefined;
    draw(root, curve, previous);
    try {
      worker = warm ?? spawn();
      warm = undefined;
    } catch {
      fail();
      return;
    }
    const current = worker;
    current.onerror = fail;
    current.onmessageerror = fail;
    current.onmessage = ({ data }: MessageEvent<Notice>) => {
      if (current !== worker) return;
      if (data.kind === "error") {
        fail();
        return;
      }
      if (data.kind === "preview") return;
      if (data.kind === "text") {
        hooks.output?.(data.sample);
        return;
      }
      const { tick } = data;
      curve.push(...tick.points);
      const part = Math.floor((10 * tick.step) / steps);
      if (reduce && last === part && data.kind === "progress") return;
      if (mode === "running" && part !== last) {
        if (part === 0 || part === 10)
          status.textContent = part === 10 ? t("train.checking") : running;
        else
          speech.textContent = t("train.progress", {
            step: tick.step,
            total: steps,
            loss: scoreText(tick.loss),
          });
      }
      last = part;
      if (tick.step === steps) main.disabled = true;
      if (tick.points.length || reduce) draw(root, curve, previous);
      value.textContent = Number.isFinite(tick.loss) ? scoreText(tick.loss) : "∞";
      const first = curve[0]?.[1] ?? tick.loss;
      if (mode === "running" && data.kind === "progress")
        flow(Number.isFinite(tick.loss) ? (tick.loss - par) / Math.max(0.01, first - par) : 1);
      if (lastLine !== tick.sample.text) {
        lastLine = tick.sample.text;
        show(tick.sample);
      }
      hooks.progress?.(tick);
      if (data.kind === "diverged") {
        root.dataset.outcome = "hot";
        draw(
          root,
          curve.map(([x, y]) => [(x * steps) / tick.step, y]),
          [],
        );
        hooks.diverged?.(tick.step);
        feedback("hot");
        end(t("train.hot"));
      } else if (data.kind === "complete") {
        const run = { config, score: data.score, curve, sample: tick.sample.text };
        const prior = best(runs);
        const improved = prior && run.score < prior.score;
        const won = run.score <= par;
        if (improved || won) root.dataset.outcome = "won";
        label.textContent = t("train.score");
        value.textContent = scoreText(run.score);
        end(t("train.finish", { score: scoreText(run.score), par: scoreText(par) }), true);
        feedback(won ? "perfect" : "finish");
        hooks.finish?.(run, runs);
        runs = remember(run, runs);
        if (!save(runs)) notice.textContent = t("train.storage");
        void dailyReward().catch(() => {
          notice.textContent = t("train.noReward");
        });
      }
    };
    post({ kind: "start", config });
  }
  main.disabled = false;
  main.onclick = () => {
    if (mode === "ready") {
      const config = hooks.settings();
      if (config) start({ ...config });
      return;
    }
    feedback("tap");
    const pause = mode === "running";
    mode = pause ? "paused" : "running";
    main.textContent = t(pause ? "train.resume" : "train.pause");
    status.textContent = pause ? t("train.paused") : running;
    hooks.paused?.(pause);
    post({ kind: pause ? "pause" : "resume" });
  };
  stop.onclick = () => {
    feedback("tap");
    end(t("train.stopped"));
    main.focus();
  };
  const dispose = () => {
    warm?.terminate();
    worker?.terminate();
    worker = undefined;
    main.onclick = null;
    stop.onclick = null;
  };
  return {
    dispose,
    post,
    preview,
    clear: () => {
      runs = [];
      return save([]);
    },
  };
}
