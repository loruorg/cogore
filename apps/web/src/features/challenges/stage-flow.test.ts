import { readFileSync } from "node:fs";
import { partName } from "@cogore/board";
import type { Messages } from "@cogore/i18n";
import type {
  BoardSnapshot,
  BuiltBoss,
  ChallengeSpec,
  ChallengeStage,
  CoreBossSpec,
} from "@cogore/schema";
import { describe, expect, it } from "vitest";
import en from "../../../../../packages/i18n/messages/en.json";
import { createChallengeBoardLabels } from "./board-labels";
import { bossChallenge, burnInLevel, carry, hashHex, runOptions, startBoard } from "./stage-flow";

const content = (file: string) =>
  JSON.parse(
    readFileSync(new URL(`../../../../../packages/content/${file}`, import.meta.url), "utf8"),
  );
const shortener = content("challenges/url-shortener.json") as ChallengeSpec;
const s3Reference = content("challenges/url-shortener.s3.ref.json") as BoardSnapshot;
const ids = (items: readonly { id: string }[]) => items.map((item) => item.id).sort();
const stage = (index: number) => shortener.stages[index] as ChallengeStage;

describe("carried boards", () => {
  it("stage 1 starts from its given board", () => {
    expect(startBoard(stage(0), undefined)).toBe(stage(0).level.given);
  });

  it("a carried stage adds only the given items that are not on the board", () => {
    const s4 = stage(3);
    const board = startBoard(s4, s3Reference);
    const added = s4.level.given.parts.filter(
      (part) => !s3Reference.parts.some((known) => known.id === part.id),
    );
    // Stage 4 of the URL shortener adds the locked clicks client and stats store.
    expect(added.map((part) => part.id).sort()).toEqual(["clicks", "stats"]);
    expect(ids(board.parts)).toEqual(ids([...s3Reference.parts, ...added]));
    expect(added.every((part) => part.locked)).toBe(true);
    // Items already on the board keep the player's version.
    for (const part of s3Reference.parts)
      expect(board.parts.find((item) => item.id === part.id)).toEqual(part);
    expect(s3Reference.parts).toHaveLength(
      (content("challenges/url-shortener.s3.ref.json") as BoardSnapshot).parts.length,
    );
  });

  it("the same given board is a no-op", () => {
    const given = stage(1).level.given;
    expect(carry(given, given)).toEqual(given);
  });

  it("the queue lab keeps its board as it is", () => {
    const queue = {
      ...stage(1),
      level: { ...stage(1).level, lab: { kind: "workQueue" } },
    } as unknown as ChallengeStage;
    const prior = { ...stage(0).level.given, parts: [] };
    expect(startBoard(queue, prior)).toBe(prior);
  });
});

describe("burn-in", () => {
  it("uses the burn-in seed and sorts all events by time", () => {
    const last = stage(3).level;
    const level = burnInLevel(last, shortener.burnIn);
    expect(level.seed).toBe(shortener.burnIn.seed);
    expect(level.events).toHaveLength(last.events.length + shortener.burnIn.events.length);
    const times = level.events.map((event) => event.at);
    expect(times).toEqual([...times].sort((a, b) => a - b));
    expect(last.seed).not.toBe(shortener.burnIn.seed);
  });

  it("keeps the authored order for the queue lab", () => {
    const late = { ...stage(0).level.events[0], at: 99 };
    const early = { ...late, at: 1 };
    const level = {
      ...stage(0).level,
      lab: { kind: "workQueue" },
      events: [late],
    } as unknown as ChallengeStage["level"];
    expect(
      burnInLevel(level, { seed: "1", events: [early] }).events.map((event) => event.at),
    ).toEqual([99, 1]);
  });
});

describe("bosses and runs", () => {
  it("a boss uses the challenge stage shape", () => {
    const spec = content("core/boss-shortener.json") as CoreBossSpec;
    const boss = { spec, stages: {} } as BuiltBoss;
    const challenge = bossChallenge(boss);
    expect(challenge.spec.id).toBe("boss-shortener");
    expect(challenge.spec.stages.map((item) => item.id)).toEqual(["s1", "s2", "s3"]);
    expect(challenge.spec.burnIn).toBe(spec.burnIn);
    expect(challenge.spec.prerequisites).toEqual([]);
  });

  it("a run hash is 64 hex digits and normal stages keep their timeline", () => {
    expect(hashHex(Array.from({ length: 32 }, (_, index) => index * 8))).toMatch(/^[a-f0-9]{64}$/);
    expect(hashHex([0, 15, 255])).toBe("000fff");
    const built = {
      spec: stage(0).level,
      par: { costUsdMonth: 1, p99Ms: 1, parts: 1 },
      boards: {},
    };
    expect(runOptions(built, 2)).toEqual({
      par: built.par,
      hintTier: 2,
      timeline: true,
      visual: false,
    });
  });

  it("names parts by type outside the queue lab", () => {
    const labels = createChallengeBoardLabels(en as Messages, "en", stage(0).level);
    expect(labels.labels.partTitle("client.web")).toBe(partName("client.web"));
    expect(labels.propertyLabels).toEqual({});
    const queue = createChallengeBoardLabels(en as Messages, "en");
    expect(queue.labels.partTitle("client.web")).toBe(en["challenge.workQueue.producer"]);
  });
});
