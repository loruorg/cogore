import { assign, measure } from "./model";
import { choice, print } from "./panel";
export const panel = {
  id: "decode-balance",
  labels: ["Slowest", "Step time", "GPU idle"],
  dials: [choice("Place by", ["Count", "KV length", "Manual"])],
  actions: ["Reset"],
  note: "1K = 1,024 tokens. Each GPU needs 4 ms plus 0.12 ms per request and 0.122 ms per 1K tokens.",
};
export function picture(slots: number[], selected = -1, live = false) {
  const { lanes, peak, slow, idle } = measure(slots);
  const pass = peak < 6.2;
  const equal = lanes.every((g) => g.time === peak);
  const art = lanes
    .map(({ kv, group, time }, i) => {
      const requests = group
        .map((n, j) => {
          const k = i * 4 + j;
          return `<button type="button" data-sound="land" ${n > 1 ? `data-travel="${n}"` : ""} data-pick="${k}" ${live ? "" : "disabled"} aria-pressed="${selected === k}" aria-label="GPU ${i + 1}, slot ${j + 1}, ${n ? `${n}K tokens` : "empty"}">
 <span style="--load:${n / 12}"></span>${n ? `${n}K` : "+"}</button>`;
        })
        .join("");
      return `<div class="lab-decode-balance-lane" data-slow="${!pass && peak === time}">
 <b>GPU ${i + 1}</b>${requests}<div>${kv}K<br><b>${time.toFixed(2)} ms</b></div>
 <div data-meter><span style="width:${(100 * time) / 8.6}%"></span></div></div>`;
    })
    .join("");
  return {
    art,
    values: [
      equal ? "All" : `GPU ${slow + 1}`,
      `${peak.toFixed(2)} ms`,
      `${(idle * 100).toFixed(1)}%`,
    ],
    pass,
    hint:
      selected >= 0
        ? "Choose a second slot to exchange the requests."
        : pass
          ? equal
            ? "Each GPU reads 15K tokens for three requests. All finish together."
            : "Short requests offset longer reads. All GPUs finish in time."
          : lanes.every((g) => g.kv === 15)
            ? "KV lengths match. One GPU has more requests."
            : "The slowest GPU sets the step time. Aim for 15K tokens and three requests each.",
  };
}
export const still = () => print(panel, picture(assign(false)));
