import en from "@cogore/i18n/messages/en" with { type: "json" };
import { diagram, label } from "../kit/diagram";
import { atTone, error, type Lamp, other } from "./model";

function lamp(x: number, name: Lamp, on: boolean) {
  const ink = on ? "var(--hot)" : "var(--silk-muted)";
  const rays = Array.from(
    { length: 8 },
    (_, i) =>
      `<path transform="rotate(${i * 45})" d="M0 -33 v-8" stroke="${ink}" stroke-width="3"/>`,
  ).join("");
  return `<g transform="translate(${x} 56)">
    ${on ? rays : ""}
    <circle r="26" fill="${on ? ink : "none"}" stroke="${ink}" stroke-width="2"/>
    ${label(0, 7, name, "middle", on ? "var(--mask)" : "var(--silk)", 21)}
  </g>`;
}

export function picture(
  t: (key: keyof typeof en) => string,
  ms: number,
  first: Lamp,
  light = atTone(ms, first),
  sounding = false,
) {
  const answer = atTone(ms, first);
  const x = 20 + ms * 0.14;
  const art =
    lamp(90, "A", light === "A") +
    lamp(230, "B", light === "B") +
    `<path d="M20 150 H300 M20 143 v14 M160 129 v28 M300 143 v14" stroke="var(--silk-muted)" stroke-width="2"/>
    <path d="M${x} 132 v36" stroke="var(--hot)" stroke-width="${2 * error * 0.14}" opacity="0.3"/>
    <path d="M${x} 124 v45" stroke="var(--hot)" stroke-width="2"/>
    <circle cx="${x}" cy="123" r="${sounding ? 10 : 5}" fill="var(--hot)"/>` +
    label(90, 182, first) +
    label(230, 182, other(first)) +
    label(20, 209, "0 s", "start") +
    label(160, 209, "1 s") +
    label(300, 209, "2 s", "end");
  return diagram(
    "lamp-timing",
    art,
    `${first} → ${other(first)}, ${ms} ± ${error} ms`,
    [
      [t("labs.lamp.start"), `${ms} ms`],
      [t("labs.lamp.error"), `±${error} ms`],
      [t("labs.lamp.result"), answer],
    ],
    t(answer === "?" ? "labs.lamp.unknown" : "labs.lamp.note"),
    answer === "B",
  );
}

export const still = () => picture((key) => en[key], 400, "A");
