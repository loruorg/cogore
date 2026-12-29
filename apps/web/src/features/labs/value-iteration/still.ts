import { frame, metrics, rows, snapshot, target } from "../environment-loop/view";
import { exit, solve, start, walls } from "./model";
export function picture(blocked: readonly number[], sweeps: number, live = false) {
  const { moves, values, change, value } = solve(blocked, sweeps);
  const cells = rows(20, (i) => {
    const v = values[i] ?? 0,
      wall = blocked.includes(i),
      end = i === exit,
      origin = i === start;
    const data = `data-cell style="--lift:${v / 10}" ${wall ? "data-wall" : ""} ${end ? "data-end" : ""}`;
    const content = end
      ? "<strong>+10</strong>"
      : wall
        ? "<b>×</b>"
        : `<strong>${origin ? "Start" : moves[i] || "·"}</strong>${v.toFixed(1)}`;
    return target(
      live && !origin && !end,
      String(i),
      `Row ${Math.floor(i / 5) + 1}, column ${1 + (i % 5)}. ${wall ? "Remove wall" : `Value ${v.toFixed(2)}. Build wall`}`,
      content,
      data,
    );
  });
  return frame(
    "lab-value-iteration-scene",
    `<div data-map>${cells}</div>`,
    metrics(["Sweep", sweeps], ["Start", value.toFixed(2)], ["Max change", change.toFixed(2)]),
    value >= 6
      ? "✓ Start can reach the exit in seven moves. Each extra move costs 7% of the remaining value."
      : value > 0
        ? "Start can reach the exit. Open a shorter route to raise its value."
        : !change && sweeps > 0
          ? "No route reaches Start. Select a wall marked × to open a path."
          : "Select a square to add or remove a wall. Each sweep moves value one square at a discount of 0.93.",
    value >= 6,
  );
}
export const still = () =>
  snapshot(
    picture(
      walls.filter((i) => i !== 7),
      7,
    ),
    "The exit pays 10 on entry. The shortest route takes seven moves. The reward is discounted six times, so Start is worth 6.47.",
  );
