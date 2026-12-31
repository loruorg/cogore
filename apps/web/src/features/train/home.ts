import { fill } from "../../lib/fill";
import type { Messages, Translate } from "../../lib/i18n-core";
import type { mountCompanion } from "../companion";
import { defaults, encode, par } from "./game";
import { element, session } from "./session";
import { highlight } from "./vocabulary";

/** Runs the default settings on the home page. A finished run opens on the training page. */
export function mountHome(root: HTMLElement, jay: ReturnType<typeof mountCompanion>): void {
  const words = JSON.parse(root.dataset.words ?? "{}") as Messages;
  const t: Translate = (key, values) => fill(words[key], values ?? {});
  const bubble = element(root, "[data-sample]");
  const count = element(root, "[data-count]");
  const start = element(root, "[data-start]");
  const more = element<HTMLAnchorElement>(root, "[data-more]");
  // The same settings give the same run, so after a run the settings are the next step.
  const lead = (next: HTMLElement, other: HTMLElement) => {
    next.classList.replace("btn-text", "btn-secondary");
    other.classList.replace("btn-secondary", "btn-text");
  };
  session(root, t, {
    settings: () => defaults,
    begin: () => {
      root.dataset.phase = "live";
      lead(start, more);
      jay.play("think");
    },
    lock: (locked) => {
      if (!locked) jay.play("idle");
    },
    paused: (paused) => jay.play(paused ? "idle" : "think"),
    diverged: () => jay.play("wrong"),
    show: (sample) => {
      highlight(bubble, sample, "");
      count.textContent =
        sample.count === 1 ? t("train.knowsOne") : t("train.knows", { count: sample.count });
      if (root.dataset.phase === "live") jay.blink();
    },
    finish: (run) => {
      root.dataset.phase = "done";
      jay.play(run.score <= par ? "win" : "right");
      more.href = `/train?r=${encode(run)}`;
      lead(more, start);
    },
  });
}
