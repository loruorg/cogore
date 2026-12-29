import { feedback } from "../../lib/feedback";
// The first daily finish can happen after the device goes offline.
import "../../state/game";
import { finishStep, refreshStudy } from "../../state/study";
import { cluster, readPlan } from "./cluster";
import { cost, faults } from "./incidents";
import {
  active,
  budget,
  dailySeed,
  day,
  duration,
  frame,
  metrics,
  type Prompt,
  play,
  type Run,
  standard,
  windowMinutes,
} from "./model";
import { extent, plot } from "./plot";
import { decode, encode, readSetup } from "./replay";
import { report, retryPoint, shareControls, summary, takeover } from "./report";
import { dollars, number, percent, readWords, timestamp } from "./words";

async function record(date: string) {
  const id = `run-${date}`;
  const first = async () => {
    if (!(await refreshStudy()).steps.has(`case:${id}`)) await finishStep("case", id);
  };
  if (navigator.locks) await navigator.locks.request(`cogore:${id}`, first);
  else await first();
}

export function mountRun(root: HTMLElement) {
  function get<E extends HTMLElement = HTMLElement>(selector: string) {
    const el = root.querySelector<E>(selector);
    if (!el) throw Error(`Missing run control ${selector}`);
    return el;
  }
  const t = readWords(root);
  const title = get("h1"),
    lead = get("[data-lead]"),
    notice = get("[data-notice]");
  const form = get<HTMLFormElement>(".run-setup");
  const graph = get<HTMLCanvasElement>(".run-plot");
  const picture = cluster(root);
  const speed = get<HTMLSelectElement>("[data-speed]");
  const pause = get("[data-pause]");
  const prompt = get("[data-alert]"),
    inspect = get("[data-inspect]"),
    readings = get("#readings");
  const picks = root.querySelectorAll<HTMLButtonElement>("[data-pick]");
  const retry = document.createElement("button");
  retry.type = "button";
  retry.className = "btn btn-primary";
  retry.textContent = t("run.repairAgain");
  const same = get("[data-same]");
  const reason = document.createElement("p");
  reason.className = "run-reason";
  same.before(retry);
  get(".run-actions").before(reason);
  const seek = get<HTMLInputElement>("#run-point");
  let run = play(dailySeed());
  let daily = true;
  let minute = 0,
    paused = false,
    timer = 0,
    clock = 0;
  let mode: "setup" | "live" | "report" = "setup";
  let current: Prompt | null = null;
  let date: string | undefined;
  let prior = -1;
  const show = (selector: string, value: string) => {
    const field = get(selector);
    if (field.textContent !== value) field.textContent = value;
  };
  const announce = (text: string) => {
    notice.textContent = text;
  };
  const draw = () => {
    const preview = mode === "setup";
    plot(
      graph,
      run,
      preview ? duration : Math.floor(minute),
      preview,
      mode === "report" ? Number(seek.value) : undefined,
    );
  };
  function switchMode(next: typeof mode) {
    mode = next;
    root.dataset.mode = mode;
    form.hidden = mode !== "setup";
    get("[data-live]").hidden = mode !== "live";
    get(".run-transport").hidden = mode !== "live";
    get("[data-report]").hidden = mode !== "report";
    get(".run-review").hidden = mode !== "report";
    get("[data-copy]").hidden = true;
    get("[data-message]").textContent = "";
    get("[data-end]").textContent = t("run.day", { n: 14 });
    lead.hidden = mode === "live";
    notice.textContent = "";
    clearTimeout(timer);
    if (mode !== "report") history.replaceState(null, "", "/run");
  }
  function preview() {
    run = play(run.seed, readPlan(form));
    show(".run-length", daily ? t("run.dailyLength") : t("run.practiceLength"));
    const { plan } = run;
    show("[data-active]", t("run.fleet", { n: number(active(plan)) }));
    show("[data-flow]", t("run.plan", { n: plan.spares * 8 }));
    show("[data-caption]", t("run.preview"));
    show("[data-loss]", metrics(plan, duration * 10, duration).loss.toFixed(3));
    picture.show(plan, 0, 10);
    draw();
  }
  function setup(seed: number) {
    switchMode("setup");
    daily = false;
    run = play(seed, standard);
    title.textContent = t("run.title");
    lead.textContent = t("run.lead");
    form.reset();
    preview();
    title.focus();
  }
  function selectPoint() {
    const at = Number(seek.value);
    show("output", timestamp(t, at));
    seek.setAttribute("aria-valuetext", timestamp(t, at));
    const event = run.events.find((e) => e.at >= at);
    show(
      "[data-near]",
      event
        ? t("run.resolve", {
            time: timestamp(t, event.at),
            action: event.kind === "trip" ? t("run.auto") : t(`run.action.${event.action}`),
          })
        : "",
    );
    draw();
  }
  function finish(shared = false) {
    switchMode("report");
    minute = duration;
    history.replaceState(null, "", `/run?r=${encode(run)}`);
    title.textContent = t("run.report");
    const { interval, spares, peak } = run.plan;
    lead.textContent = t("run.settings", { interval, spares, peak: (peak / 10000).toFixed(4) });
    show("[data-caption]", t("run.curve"));
    show("[data-loss]", frame(run, duration).loss.toFixed(3));
    report(root, t, run);
    const missed = retryPoint(run);
    const repair = missed?.kind === "alarm" ? missed : undefined;
    retry.hidden = reason.hidden = !repair;
    same.classList.toggle("btn-primary", !repair);
    same.classList.toggle("btn-text", !!repair);
    if (repair) {
      reason.textContent = t("run.repairGap", {
        time: timestamp(t, repair.at),
        cause: t(`run.cause.${repair.cause}`),
        amount: dollars(t, repair.waste),
      });
      retry.onclick = () => {
        feedback("run");
        start(takeover(run, repair.at), repair.at);
        inspect.focus({ preventScroll: true });
      };
    }
    seek.value = String(repair?.at ?? run.events.find((e) => e.kind === "alarm")?.at ?? 0);
    selectPoint();
    if (shared) return;
    feedback("finish");
    announce(summary(t, run));
    title.focus();
    if (date) void record(date).catch(() => show("[data-message]", t("run.progressError")));
  }

  function alarm(p: Prompt) {
    const {
      signal,
      repeat,
      node,
      options,
      readings: [a, b, c],
    } = p.evidence;
    const head = t(`run.alert.${signal}`, { node, rank: 8 * (node - 1) });
    const hint = t(`run.hint.${signal}`);
    show("[data-symptom]", head);
    show("[data-hint]", repeat ? t("run.follow", { n: node }) : hint);
    inspect.textContent = t(`run.inspect.${signal}`);
    inspect.setAttribute("aria-expanded", String(repeat));
    readings.hidden = !repeat;
    show("[data-read]", t(`run.read.${signal}`, { a, b, c }));
    show("[data-clue]", t(`run.clue.${p.cause}`));
    picks.forEach((button, i) => {
      const action = options[i];
      const name = button.querySelector("span"),
        small = button.querySelector("small");
      if (name) name.textContent = t(`run.action.${action}`);
      if (small) small.textContent = t("run.min", { n: cost(action, p.ready) });
    });
    announce(`${head}. ${hint} ${t("run.slow", { n: windowMinutes })}`);
  }

  function result(now: number) {
    const i = run.events.findLastIndex((e) => e.at <= now);
    if (i === prior) return;
    prior = i;
    const event = run.events[i];
    const action =
      event?.kind === "trip" ? t("run.auto") : event ? t(`run.action.${event.action}`) : "";
    const heading = event ? t("run.result", { action, n: event.minutes }) : t("run.now");
    const outcome = !event
      ? t("run.tip")
      : event.kind === "trip"
        ? t("run.trip", { n: event.node })
        : event.containment
          ? t("run.hold")
          : event.action === faults[event.cause].repair || faults[event.cause].repair === "wait"
            ? t("run.clear")
            : t("run.persists");
    show("[data-result]", heading);
    show(
      "[data-outcome]",
      event?.kind === "alarm" && event.move.delay === windowMinutes ? t("run.timeout") : outcome,
    );
    const pace =
      event?.kind === "alarm" &&
      event.action !== faults[event.cause].repair &&
      faults[event.cause].repair !== "wait"
        ? t("run.paced", { n: faults[event.cause].speed * 10 })
        : "";
    const lost = event?.lost ? t("run.rewind", { n: number(event.lost) }) : "";
    show("[data-rollback]", [pace, lost].filter(Boolean).join(" "));
    if (event) announce(`${heading}. ${outcome}`);
  }

  function update() {
    const now = Math.floor(minute);
    const point = frame(run, now);
    const pending = run.pending && now >= run.pending.at ? run.pending : null;
    if (pending !== current) {
      current = pending;
      if (current) alarm(current);
    }
    prompt.hidden = !current;
    get("[data-watch]").hidden = !!current;
    get("[data-jump]").hidden = !run.pending || paused;
    const delay = current ? now - current.at : 0;
    const time = timestamp(t, now);
    if (title.textContent !== time) title.textContent = time;
    show("[data-end]", t("run.day", { n: day(extent(now) - 1) }));
    show("[data-active]", t("run.fleet", { n: number(active(run.plan)) }));
    show(
      "[data-flow]",
      paused
        ? t("run.paused")
        : point.speed
          ? t("run.flow", { n: (point.rate / 1e6).toFixed(2) })
          : point.saving && !current
            ? t("run.saving")
            : t("run.stopped"),
    );
    show(
      "[data-caption]",
      point.samples
        ? t("run.trainLoss", {
            train: point.samples.train.toFixed(3),
            valid: point.samples.valid.toFixed(3),
          })
        : t("run.curve"),
    );
    show("[data-loss]", point.samples ? "" : point.loss.toFixed(3));
    show("[data-left]", dollars(t, budget - point.burned));
    show("[data-useful]", `${percent(point.share)}%`);
    show("[data-tokens]", t("run.billions", { n: number(point.tokens / 1e9) }));
    show("[data-waste]", dollars(t, point.wasted));
    picture.show(run.plan, current?.evidence.node ?? 0, paused ? 0 : point.speed, true);
    if (current) {
      const left = windowMinutes - delay;
      show("[data-time]", paused ? t("run.paused") : t("run.slow", { n: left }));
      get<HTMLProgressElement>("progress").value = left;
    } else result(now);
    draw();
  }
  function choose(pick: number, timeout = false) {
    if (!current) return;
    const delay = Math.min(windowMinutes, Math.floor(minute - current.at));
    if (!timeout) {
      feedback("pick");
      clock = performance.now();
    }
    run = play(run.seed, run.plan, [...run.moves, { pick, delay }]);
    update();
  }
  function tick() {
    clearTimeout(timer);
    if (mode !== "live" || paused || document.hidden) return;
    const now = performance.now();
    const dt = (now - clock) / 1000;
    clock = now;
    const before = Math.floor(minute);
    if (current) {
      minute = Math.min(current.at + windowMinutes, minute + dt);
      if (minute >= current.at + windowMinutes)
        choose(current.evidence.options.indexOf("wait"), true);
    } else minute = Math.min(run.pending?.at ?? duration, minute + dt * 180 * Number(speed.value));
    if (minute >= duration) return finish();
    if (Math.floor(minute) !== before) update();
    timer = window.setTimeout(tick, current ? 200 : 125);
  }
  function resumeClock() {
    clock = performance.now();
    tick();
  }
  function start(next: Run, at = 0, fromSetup = false) {
    switchMode("live");
    run = next;
    minute = at;
    current = null;
    paused = false;
    pause.textContent = t("run.pause");
    prior = -2;
    date =
      fromSetup && run.seed === dailySeed() ? new Date().toISOString().slice(0, 10) : undefined;
    update();
    title.focus();
    resumeClock();
  }
  function toggle() {
    paused = !paused;
    pause.textContent = t(paused ? "run.resume" : "run.pause");
    feedback("tap");
    update();
    resumeClock();
  }
  form.addEventListener("change", () => {
    feedback("pick");
    preview();
  });
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    feedback("run");
    start(play(daily ? dailySeed() : run.seed, readPlan(form)), 0, daily);
  });
  pause.addEventListener("click", toggle);
  get("[data-jump]").addEventListener("click", () => {
    if (!run.pending || paused) return;
    feedback("tap");
    minute = run.pending.at;
    update();
    resumeClock();
    inspect.focus({ preventScroll: true });
  });
  speed.addEventListener("change", () => feedback("pick"));
  inspect.addEventListener("click", () => {
    feedback("tap");
    readings.hidden = !readings.hidden;
    inspect.setAttribute("aria-expanded", String(!readings.hidden));
    if (!readings.hidden) announce(readings.textContent ?? "");
  });
  picks.forEach((button, i) => {
    button.addEventListener("click", () => choose(i));
  });
  seek.addEventListener("input", selectPoint);
  get("[data-take]").addEventListener("click", () => {
    feedback("run");
    const at = Number(seek.value);
    start(takeover(run, at), at);
  });
  get("[data-same]").addEventListener("click", () => {
    feedback("run");
    start(play(run.seed, run.plan), 0, true);
  });
  get("[data-new]").addEventListener("click", () => {
    feedback("tap");
    let seed: number;
    do {
      seed = crypto.getRandomValues(new Uint32Array(1))[0];
    } while (seed === run.seed || seed === dailySeed());
    setup(seed);
  });
  shareControls(root, t, () => run);
  document.addEventListener("visibilitychange", resumeClock);
  document.addEventListener("cogore:appearance", draw);
  document.addEventListener("keydown", (event) => {
    if (
      mode !== "live" ||
      event.repeat ||
      event.defaultPrevented ||
      event.altKey ||
      event.metaKey ||
      event.ctrlKey ||
      document.querySelector("dialog[open]")
    )
      return;
    if (event.target instanceof HTMLSelectElement || event.target instanceof HTMLInputElement)
      return;
    if (event.code === "Space") {
      event.preventDefault();
      toggle();
    } else if (current && /^[1-4]$/.test(event.key)) {
      event.preventDefault();
      choose(Number(event.key) - 1);
    }
  });
  new ResizeObserver(draw).observe(graph);
  const params = new URLSearchParams(location.search);
  const shared = decode(params.get("r") ?? "");
  const setupPlan = readSetup(params.get("start") ?? "");
  if (shared) {
    run = shared;
    finish(true);
  } else if (setupPlan) start(play(dailySeed(), setupPlan), 0, true);
  else {
    preview();
    if (params.has("r")) show("[data-lead]", t("run.invalid"));
  }
  root.dataset.ready = "";
}
