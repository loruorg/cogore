import { describe, expect, it } from "vitest";
import { boardName, nextBoardTitle } from "./board-title";

const date = new Date(2026, 9, 6, 12);

describe("board names", () => {
  it("numbers a new board after the boards that exist", () => {
    expect(nextBoardTitle([], date)).toBe("Board 1, 6 Oct");
    expect(nextBoardTitle(["Sandbox", "Orders design"], date)).toBe("Board 3, 6 Oct");
  });
  it("skips a number that a board already uses", () => {
    expect(nextBoardTitle(["Board 2, 5 Oct", "Cache"], date)).toBe("Board 3, 6 Oct");
    expect(nextBoardTitle(["Board 1, 5 Oct", "Board 2"], date)).toBe("Board 3, 6 Oct");
  });
  it("keeps real titles, old ones included, and names empty ones", () => {
    expect(boardName("Sandbox", 1, date.toISOString())).toBe("Sandbox");
    expect(boardName("Orders design", 2, date.toISOString())).toBe("Orders design");
    expect(boardName("Untitled board", 2, date.toISOString())).toBe("Board 2, 6 Oct");
    expect(boardName("  ", 4, "not a date")).toBe("Board 4");
  });
});
