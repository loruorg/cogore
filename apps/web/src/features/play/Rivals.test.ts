import { describe, expect, it } from "vitest";
import { translator } from "../../lib/i18n";
import { rivalLines } from "./Rivals";

const t = translator();
const row = (userId: string, handle: string, costUsdMonth: number) => ({
  userId,
  handle,
  costUsdMonth,
  p99Ms: 80,
  parts: 4,
  runId: `run-${userId}`,
});

describe("rivalLines", () => {
  it("names each rival's best cost beside the player's own, with units", () => {
    const lines = rivalLines(
      { levelRef: "signal-01", me: row("me", "you", 41), items: [row("a", "ana", 38)] },
      t,
    );
    expect(lines).toEqual([{ userId: "a", text: "@ana: 38 USD/mo. You: 41 USD/mo." }]);
  });

  it("shows nothing before the player passed the level or with no rivals", () => {
    expect(rivalLines(null, t)).toEqual([]);
    expect(
      rivalLines({ levelRef: "signal-01", me: null, items: [row("a", "ana", 38)] }, t),
    ).toEqual([]);
    expect(rivalLines({ levelRef: "signal-01", me: row("me", "you", 41), items: [] }, t)).toEqual(
      [],
    );
  });
});
