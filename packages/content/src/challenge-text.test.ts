import type { ChallengeText, LevelText, Locale, LocalePack } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import de from "../text/de/challenges/work-queue.json";
import en from "../text/en/challenges/work-queue.json";
import es from "../text/es/challenges/work-queue.json";
import fr from "../text/fr/challenges/work-queue.json";
import italian from "../text/it/challenges/work-queue.json";
import ja from "../text/ja/challenges/work-queue.json";
import ko from "../text/ko/challenges/work-queue.json";
import pt from "../text/pt/challenges/work-queue.json";
import ru from "../text/ru/challenges/work-queue.json";
import tr from "../text/tr/challenges/work-queue.json";
import zh from "../text/zh/challenges/work-queue.json";
import { challengeText } from "./pack.js";

const stage: LevelText = {
  title: "One owner",
  brief: "Reserve one job.",
  pager: "Two workers are ready.",
  hints: ["Check the claim.", "Use one current owner.", "Make the claim atomic."],
  explanation: "Only one worker can own the job.",
  concept_card: "A job has 1 current owner.",
  options: { safe: "Atomic claim", unsafe: "Read then write" },
  steps: { reserve: "Reserve", complete: "Complete" },
  worked: { owner: "Worker 1", attempt: "Attempt 1" },
};
const source: ChallengeText = {
  title: "Build a work queue",
  brief: "Keep jobs safe through failure.",
  focus: "Job ownership",
  stages: {
    s1: stage,
    s2: { ...stage, title: "Finish once", options: null, steps: null },
  },
  burnIn: "Check the final design with a worker fault.",
  attribution: "Product names belong to their owners.",
};

function pack(locale: Locale, text?: ChallengeText): LocalePack {
  return {
    schema: 1,
    contentVersion: "dev-queue-text",
    locale,
    levels: {},
    challenges: text ? { "work-queue": text } : {},
    concepts: {},
    comparisons: {},
    dailyReserve: {},
  };
}

// Missing fields can occur in a cached app-shell pack during a locale update.
function partial(text: unknown): ChallengeText {
  return JSON.parse(JSON.stringify(text)) as ChallengeText;
}

function freeze<T>(value: T): T {
  if (value && typeof value === "object") {
    for (const item of Object.values(value)) freeze(item);
    Object.freeze(value);
  }
  return value;
}

describe("challenge text from the same content version", () => {
  it("keeps translated fields and fills missing challenge, stage, and hint fields", () => {
    const local = partial({
      title: "Une file de travail",
      stages: { s1: { title: "Un seul responsable", hints: ["Vérifiez la réservation."] } },
    });
    const result = challengeText(pack("en", source), pack("fr", local), "work-queue");

    expect(result.title).toBe("Une file de travail");
    expect(result.brief).toBe(source.brief);
    expect(result.focus).toBe(source.focus);
    expect(result.burnIn).toBe(source.burnIn);
    expect(result.attribution).toBe(source.attribution);
    expect(result.stages.s1?.title).toBe("Un seul responsable");
    expect(result.stages.s1?.brief).toBe(stage.brief);
    expect(result.stages.s1?.hints).toEqual([
      "Vérifiez la réservation.",
      stage.hints[1],
      stage.hints[2],
    ]);
    expect(result.stages.s2).toEqual(source.stages.s2);
  });

  it("fills missing nested choice, step, and worked text without losing translated values", () => {
    const local = partial({
      stages: {
        s1: {
          options: { safe: "Réservation atomique" },
          steps: { complete: "Terminer" },
          worked: { owner: "Travailleur 1" },
        },
        s2: { options: { unknown: "Unused choice" }, steps: { unknown: "Unused step" } },
      },
    });
    const result = challengeText(pack("en", source), pack("fr", local), "work-queue");

    expect(result.stages.s1?.options).toEqual({
      safe: "Réservation atomique",
      unsafe: "Read then write",
    });
    expect(result.stages.s1?.steps).toEqual({ reserve: "Reserve", complete: "Terminer" });
    expect(result.stages.s1?.worked).toEqual({ owner: "Travailleur 1", attempt: "Attempt 1" });
    expect(result.stages.s2?.options).toBeNull();
    expect(result.stages.s2?.steps).toBeNull();
  });

  it("uses the English challenge if the local challenge is absent", () => {
    expect(challengeText(pack("en", source), pack("ja"), "work-queue")).toEqual(source);
  });

  it("uses English stages if the local stage collection is absent", () => {
    const local = partial({ focus: "Réservation" });
    const result = challengeText(pack("en", source), pack("fr", local), "work-queue");
    expect(result.focus).toBe("Réservation");
    expect(result.stages).toEqual(source.stages);
  });

  it("ignores a translated stage which is absent from the English challenge", () => {
    const local = partial({ stages: { s9: stage, s1: { title: "Un seul responsable" } } });
    const result = challengeText(pack("en", source), pack("fr", local), "work-queue");
    expect(Object.keys(result.stages)).toEqual(["s1", "s2"]);
    expect(result.stages.s9).toBeUndefined();
  });

  it("rejects a different content version before using translated or fallback text", () => {
    for (const local of [pack("fr"), pack("fr", source)]) {
      local.contentVersion = "dev-another-queue";
      expect(() => challengeText(pack("en", source), local, "work-queue")).toThrow(
        "Locale versions do not match",
      );
    }
  });

  it("rejects a missing English challenge even if the local pack has that challenge", () => {
    expect(() => challengeText(pack("en"), pack("fr", source), "work-queue")).toThrow(
      "Challenge text is missing: work-queue",
    );
  });

  it("does not change either source pack when it merges partial text", () => {
    const english = freeze(pack("en", structuredClone(source)));
    const local = freeze(
      pack("fr", partial({ stages: { s1: { hints: ["Vérifiez la réservation."] } } })),
    );
    const before = JSON.stringify({ english, local });
    challengeText(english, local, "work-queue");
    expect(JSON.stringify({ english, local })).toBe(before);
    expect(english.locale).toBe("en");
    expect(local.locale).toBe("fr");
  });

  it("preserves every authored field in each of the 11 complete challenge texts", () => {
    const texts: Record<Locale, unknown> = { en, fr, de, es, pt, it: italian, ru, tr, zh, ja, ko };
    const read = (locale: Locale): ChallengeText =>
      JSON.parse(JSON.stringify(texts[locale])) as ChallengeText;
    const english = freeze(pack("en", read("en")));
    const locales: Locale[] = ["en", "fr", "de", "es", "pt", "it", "ru", "tr", "zh", "ja", "ko"];
    for (const locale of locales) {
      const text = read(locale);
      const local = freeze(pack(locale, text));
      expect(challengeText(english, local, "work-queue"), locale).toEqual(text);
      expect(local.locale).toBe(locale);
    }
  });
});
