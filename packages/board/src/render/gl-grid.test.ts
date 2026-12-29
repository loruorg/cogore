import { expect, it } from "vitest";
import { RenderGrid } from "./gl-grid";

it("culls by numeric cells, keeps paint order, and reuses output while the camera stays in its cells", () => {
  const grid = new RenderGrid();
  grid.add(0, 500, 500, 20, 20);
  grid.add(1, 0, 0, 20, 20);
  grid.add(2, 220, 0, 100, 20);
  expect(grid.query(0, 0, 300, 200)).toBe(true);
  expect([...grid.visible.slice(0, grid.count)]).toEqual([1, 2]);
  const output = grid.visible;
  expect(grid.query(10, 10, 290, 190)).toBe(false);
  expect(grid.visible).toBe(output);
  expect(grid.query(500, 500, 30, 30)).toBe(true);
  expect([...grid.visible.slice(0, grid.count)]).toEqual([0]);
});
it("includes a wide trace without allocating every crossed cell and invalidates after an edit", () => {
  const grid = new RenderGrid();
  grid.add(0, -100000, -100000, 200000, 200000);
  grid.add(1, 0, 0, 20, 20);
  grid.query(0, 0, 40, 40);
  expect([...grid.visible.slice(0, grid.count)]).toEqual([0, 1]);
  grid.clear();
  grid.add(0, 500, 500, 20, 20);
  grid.query(0, 0, 40, 40);
  expect(grid.count).toBe(0);
});
it("moves and removes existing instances without retaining their old cells", () => {
  const grid = new RenderGrid();
  grid.add(0, 10, 10, 20, 20);
  grid.add(1, 20, 20, 20, 20);
  grid.query(0, 0, 200, 200);
  grid.add(0, 600, 600, 20, 20);
  grid.query(0, 0, 200, 200);
  expect([...grid.visible.slice(0, grid.count)]).toEqual([1]);
  grid.trim(1);
  grid.query(0, 0, 200, 200);
  expect(grid.count).toBe(0);
  grid.query(550, 550, 100, 100);
  expect([...grid.visible.slice(0, grid.count)]).toEqual([0]);
  grid.add(0, 610, 610, 20, 20);
  expect(grid.query(550, 550, 100, 100)).toBe(false);
});
