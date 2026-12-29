import { feedback } from "../../lib/feedback";
import { fill } from "../../lib/fill";
import type { Messages, Translate } from "../../lib/i18n-core";
import { mountCompanion } from "../companion";
import {
  budget,
  decode,
  defaults,
  fields,
  par,
  plan,
  type RecordRun,
  scoreText,
  suggestion,
} from "./game";
import { draw, referenceLoss } from "./graph";
import { best, readRuns, remember } from "./history";
import { element, session } from "./session";
import { settings } from "./settings";
import { address, download, share } from "./share";
import { highlight, type Sample } from "./vocabulary";

const fmt = (n: number) => n.toLocaleString("en");
export function mountPage(root: HTMLElement) {
  const words = JSON.parse(root.dataset.words ?? "{}") as Messages;
  const t: Translate = (key, values) => fill(words[key], values ?? {});
  const get = <T extends HTMLElement = HTMLElement>(s: string) => element<T>(root, s);
  const stat = (key: string, val: string) => {
    get(`[data-stat="${key}"]`).textContent = val;
  };
  const form = get<HTMLFormElement>("[data-complete]");
  const result = get(".train-result");
  const edit = get<HTMLButtonElement>("[data-edit]");
  const start = get<HTMLButtonElement>("[data-start]");
  const status = get("[data-status]");
  const controls = get(".train-main");
  const shareControls = get(".train-result .train-actions");
  function showResult(visible: boolean) {
    result.hidden = !visible;
    status.classList.toggle("sr-only", visible);
    edit.hidden = !visible;
    const position = visible ? shareControls : status;
    if (position.nextElementSibling !== controls) position.after(controls);
    start.classList.toggle("btn-primary", !visible);
    start.classList.toggle("btn-secondary", visible);
  }
  const runs = get("[data-runs]");
  const list = get("ol");
  const details = get(".train-live");
  const shared = get("[data-shared]");
  const notice = get("[data-notice]");
  const meter = get<HTMLProgressElement>("progress");
  const stage = get(".train-stage");
  const previous = get("[data-history]");
  const next = get<HTMLButtonElement>("[data-suggestion]");
  const bubble = get("[data-sample]");
  const count = get("[data-count]");
  const jay = mountCompanion(get("[data-bird]"), { size: 160 });
  const config = { ...defaults };
  const code = new URL(location.href).searchParams.get("r");
  const target = decode(code);
  let current: RecordRun | undefined;
  let recent = readRuns();
  let active = plan(config);
  let reference = best(recent);
  const recover = document.createElement("button");
  recover.className = "btn btn-secondary";
  recover.type = "button";
  recover.hidden = true;
  controls.append(recover);
  let prompt = "";
  const budgetLabel = (amount: number) => {
    get("[data-budget]").textContent = t("train.remaining", { amount });
  };
  function speak(sample: Sample, prefix = "") {
    highlight(bubble, sample, prefix);
    count.textContent =
      sample.count === 1 ? t("train.knowsOne") : t("train.knows", { count: sample.count });
    if (root.dataset.phase === "running") jay.blink();
  }
  function focusStage() {
    start.focus({ preventScroll: true });
    root.scrollIntoView({ block: "start", behavior: "instant" });
  }
  const setup = settings(root, config, t, () => {
    if (root.dataset.phase !== "ready") {
      current = undefined;
      root.dataset.phase = "ready";
      delete stage.dataset.outcome;
      showResult(false);
      details.hidden = previous.hidden = true;
      get(".train-meter").hidden = get("[data-progress]").hidden = true;
      get("[data-earned]").textContent = "";
      get("[data-value]").textContent = "";
      get("[data-label]").textContent = t("train.loss");
      get("[data-status]").textContent = t("train.ready");
      notice.textContent = "";
      history.replaceState(null, "", location.pathname);
      draw(stage, [], []);
      historyRows(recent);
      jay.play("idle");
    }
    recover.hidden = true;
    const replay =
      target &&
      fields.every((k) => target.config[k] === config[k]) &&
      config.seed === target.config.seed;
    start.textContent = t(replay ? "train.replay" : "train.start");
    control.preview(config);
  });
  function historyRows(items: RecordRun[]) {
    runs.hidden = !items.length;
    list.replaceChildren();
    for (const run of items) {
      const row = document.createElement("li");
      const score = document.createElement("strong");
      score.textContent = scoreText(run.score);
      const info = document.createElement("span");
      const c = run.config;
      info.textContent = (["width", "layers", "heads", "rate"] as const)
        .map((k) => `${t(`train.${k}`)} ${c[k]}`)
        .join(" · ");
      const load = document.createElement("button");
      load.type = "button";
      load.className = "btn btn-secondary";
      load.textContent = t("train.load");
      load.onclick = () => {
        feedback("pick");
        setup.use(c);
        focusStage();
      };
      row.append(score, info, load);
      list.append(row);
    }
  }
  historyRows(recent);
  const control = session(stage, t, {
    settings: setup.read,
    lock(locked) {
      setup.lock(locked);
      runs.hidden = locked || !recent.length;
      if (!locked) {
        root.dataset.phase = "stopped";
        if (stage.dataset.outcome !== "hot") jay.play("idle");
      }
    },
    begin() {
      root.dataset.phase = "running";
      current = undefined;
      shared.hidden = true;
      showResult(false);
      details.hidden = false;
      reference = best(recent);
      recover.hidden = true;
      previous.textContent = "";
      previous.hidden = !reference?.curve.length;
      get("[data-earned]").textContent = "";
      get("[data-output]").textContent = "";
      get<HTMLButtonElement>("[data-complete] button").disabled = false;
      get("[data-axis]").textContent = t("train.loss");
      get(".train-meter").hidden = get("[data-progress]").hidden = false;
      meter.value = 1;
      active = plan(config);
      budgetLabel(budget / 1e9);
      for (const key of ["rateNow", "norm", "speed"]) stat(key, "…");
      history.replaceState(null, "", location.pathname);
      jay.play("think");
      focusStage();
    },
    show: speak,
    paused(paused) {
      jay.play(paused ? "idle" : "think");
    },
    diverged(steps) {
      previous.hidden = true;
      get("[data-axis]").textContent = t("train.early", { steps });
      jay.play("wrong");
      const rate = config.rate > 0.008 ? 0.008 : 0.001;
      if (config.rate === rate) return;
      recover.textContent = t("train.recover", { rate });
      recover.hidden = false;
      recover.onclick = () => {
        setup.use({ ...config, rate });
        start.click();
      };
    },
    progress(tick) {
      get("[data-axis]").textContent = t("train.step", {
        step: fmt(tick.step),
        total: fmt(active.steps),
      });
      if (reference) {
        const loss = referenceLoss(reference.curve, tick.step / active.steps);
        if (loss !== undefined)
          previous.textContent = t("train.compareNow", { loss: scoreText(loss) });
      }
      meter.value = 1 - tick.step / active.steps;
      const amount = tick.step === active.steps ? 0 : (budget - active.cost * tick.step) / 1e9;
      budgetLabel(Number(amount.toFixed(1)));
      stat("rateNow", tick.rate.toPrecision(3));
      stat("norm", tick.norm.toFixed(3));
      stat("speed", tick.speed.toFixed(1));
    },
    finish(run, prior) {
      current = run;
      root.dataset.phase = "done";
      get(".train-meter").hidden = get("[data-progress]").hidden = details.hidden = true;
      const before = best(prior);
      if (before) {
        const gap = scoreText(Math.abs(run.score - before.score));
        previous.textContent = t(
          Number(gap) === 0
            ? "train.compareTie"
            : run.score < before.score
              ? "train.compareWin"
              : "train.compareMiss",
          { gap },
        );
        previous.hidden = false;
      }
      const won = run.score <= par;
      const improved = before && run.score < before.score;
      jay.play(improved || won ? "win" : "right");
      get("[data-earned]").textContent = [
        won ? t("train.beat") : "",
        improved ? t("train.best") : "",
      ]
        .filter(Boolean)
        .join(" · ");
      get("[data-previous]").textContent = before
        ? t("train.previous", { score: scoreText(before.score) })
        : t("train.noBest");
      const gap = scoreText(Math.abs(run.score - par));
      get("[data-par]").textContent = t(
        Number(gap) === 0 ? "train.equal" : won ? "train.below" : "train.above",
        { gap },
      );
      get("[data-ppl]").textContent = Math.exp(run.score).toFixed(2);
      const { reason, button, next: change } = suggestion(run.config, run.score);
      const c = run.config;
      get("[data-reason]").textContent = t(reason, {
        rate: c.rate,
        heads: c.heads,
        context: c.context,
        tokens: fmt(c.batch * c.context),
        cost: Number((active.cost / 1e6).toFixed(1)),
        steps: fmt(
          reason === "train.warming"
            ? Math.floor((active.steps * c.warmup) / 100) - 1
            : active.steps,
        ),
      });
      next.textContent = t(button, change);
      next.onclick = () => {
        setup.use(change);
        start.click();
      };
      history.replaceState(null, "", address(run));
      showResult(true);
      historyRows(prior);
      recent = remember(run, prior);
    },
    output(sample) {
      speak(sample, prompt);
      get("[data-output]").textContent = prompt + sample.text;
      get<HTMLButtonElement>("[data-complete] button").disabled = false;
      jay.play("right");
      get(".train-voice").scrollIntoView({ block: "nearest", behavior: "instant" });
    },
  });
  if (code !== null) {
    shared.hidden = false;
    shared.textContent = target
      ? t("train.shared", { score: scoreText(target.score) })
      : t("train.unavailable");
  }
  setup.use(target?.config ?? defaults);
  edit.onclick = () => {
    feedback("tap");
    setup.use(config);
    const first = get<HTMLInputElement>("[name=width]:checked");
    first.focus({ preventScroll: true });
    get(".train-choices").scrollIntoView({ block: "nearest", behavior: "instant" });
  };
  get("[data-clear]").onclick = () => {
    feedback("tap");
    if (!control.clear()) {
      notice.textContent = t("train.noSave");
      return;
    }
    reference = undefined;
    recent = [];
    historyRows([]);
    previous.hidden = true;
    element(stage, "[data-past]").setAttribute("d", "");
    get("[data-previous]").textContent = "";
  };
  get("[data-share]").onclick = async () => {
    if (current) {
      feedback("tap");
      notice.textContent = await share(current, t);
    }
  };
  get("[data-png]").onclick = () => {
    if (current) {
      feedback("tap");
      try {
        download(root, current, t);
      } catch {
        notice.textContent = t("train.cardError");
      }
    }
  };
  form.onsubmit = (event) => {
    event.preventDefault();
    if (!current) return;
    feedback("tap");
    const fields = new FormData(form);
    prompt = String(fields.get("prompt") ?? "");
    get<HTMLButtonElement>("[data-complete] button").disabled = true;
    control.post({
      kind: "write",
      prompt,
      temp: Number(fields.get("temp")),
      seed: crypto.getRandomValues(new Uint32Array(1))[0] ?? 1,
    });
  };
}
