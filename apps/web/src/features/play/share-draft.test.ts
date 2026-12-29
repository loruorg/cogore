import { expect, it } from "vitest";
import { authoredShareDraft } from "./share-draft";

it("shares the authored run board and exact seed without a lab override", () => {
  const board = {
    schema: 1,
    catalogVersion: "1",
    priceTable: "base",
    parts: [],
    connections: [],
    zones: [],
  };
  const draft = authoredShareDraft({
    levelRef: "signal-01",
    board,
    seed: "18446744073709551615",
    answer: null,
    checkpoints: [],
  });
  expect(draft.kind).toBe("run");
  expect(draft.source).toEqual({
    type: "snapshot",
    levelRef: "signal-01",
    board,
    seed: "18446744073709551615",
    answer: null,
    checkpoints: [],
  });
  expect(draft.source).not.toHaveProperty("snapshot");
  expect(draft.source).not.toHaveProperty("lab");
  expect(draft.public).toBe(false);
});

it("keeps the daily identity with its fixed seed and checkpoint boards", () => {
  const board = { parts: [], connections: [] },
    checkpoints = [{ tick: 50, board }];
  const draft = authoredShareDraft({ levelRef: "daily:17", board, seed: "72", checkpoints }, 17);
  expect(draft.kind).toBe("daily");
  expect(draft).toHaveProperty("dailyNumber", 17);
  expect(draft.source).toMatchObject({ levelRef: "daily:17", board, seed: "72", checkpoints });
});
