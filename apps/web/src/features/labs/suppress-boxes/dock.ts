// A top view of the loading dock. The floor, vehicles and overlays share one coordinate system.
export const ink = "var(--silk)",
  paper = "var(--mask-raised)",
  muted = "var(--silk-muted)";
export const good = "var(--ok)",
  hot = "var(--hot)";
function repeat(n: number, draw: (i: number) => string) {
  return Array.from({ length: n }, (_, i) => draw(i)).join("");
}
export function floor() {
  const shutters = repeat(
    3,
    (i) => `<g transform="translate(${20 + i * 124} 0)">
 <path d="M0 0h72v24H0z" fill="${ink}" opacity=".16"/>
 <path d="${repeat(5, (j) => `M3 ${3 + 4 * j}h66`)}" stroke="${muted}" opacity=".65"/>
 <path d="M-4 0v28M76 0v28" stroke="${ink}" stroke-width="6"/>
 <path d="M-7 16h6m74 0h6" stroke="${paper}" stroke-width="3"/>
 <path d="M0 25h72" stroke="${ink}" stroke-width="3"/>
 <path d="M-4 35v22m80-22v22" stroke="${muted}" stroke-width="2" opacity=".65"/>
 </g>`,
  );
  return `<rect width="360" height="180" fill="var(--mask-sunken)"/>
 <g fill="${ink}" opacity=".065"><path d="M0 0H360V54H0ZM0 142H360V180H0Z"/></g>
 <path d="M0 59H360M0 140H360" stroke="${muted}" stroke-width="1.5" stroke-dasharray="12 8" opacity=".6"/>
 <path d="${repeat(10, (i) => `M${84 + 17 * i} 151l-12 22`)}" stroke="${muted}" opacity=".42" stroke-width="8"/>
 <path d="M16 93h28V84l18 15-18 15v-9H16zm328 0h-28V84l-18 15 18 15v-9h28z" fill="${muted}" opacity=".35"/>
 ${shutters}`;
}
export function dock(label: string, objects: string) {
  return `<svg viewBox="0 0 360 180" role="img" aria-label="${label}" fill="${ink}">${floor()}${objects}</svg>`;
}
export function pallet(x: number, y: number, size = 1) {
  return `<g transform="translate(${x} ${y}) scale(${size})">
 <rect x="-16" y="-12" width="36" height="30" rx="2" opacity=".24"/>
 <rect x="-18" y="-15" width="36" height="30" rx="2" fill="${muted}"/>
 <path d="${repeat(7, (i) => `M${-15 + i * 5} -14v28`)}" stroke="${ink}" stroke-width="2"/>
 <rect x="-14" y="-12" width="28" height="24" rx="1.5" fill="${paper}"/>
 <path d="M-14 0h28M0-12v24M-8-12v24M8-12v24" stroke="${muted}" stroke-width="2"/>
 </g>`;
}
export function worker(x: number, y: number, size = 1, angle = 0) {
  return `<g transform="translate(${x} ${y}) rotate(${angle}) scale(${size})">
 <ellipse cx="3" cy="4" rx="11" ry="8" opacity=".2"/>
 <path d="M-5 4v6m10-6v-10" stroke="${ink}" stroke-width="5" stroke-linecap="round"/>
 <rect x="-13" y="-5" width="26" height="11" rx="5.5"/>
 <path d="M-8-4v9M8-4v9" stroke="${paper}" stroke-width="2"/>
 <circle r="7" stroke="${paper}" stroke-width="1.4"/>
 <path d="M-5-2Q0-6 5-2M-6 3h12" stroke="${paper}" stroke-width="1.5" fill="none" stroke-linecap="round"/>
 </g>`;
}
export function forklift(x: number, y: number, size = 1, angle = 0) {
  return `<g transform="translate(${x} ${y}) rotate(${angle}) scale(${size})">
 <rect x="-15" y="-16" width="55" height="41" rx="9" opacity=".25"/>
 <path d="M-41-10h26v20h-26" fill="none" stroke="${ink}" stroke-width="4"/>
 <rect x="-20" y="-20" width="6" height="40" rx="1"/>
 ${[-22, 15].map((t) => `<rect x="-11" y="${t}" width="14" height="7" rx="2"/><rect x="21" y="${t}" width="11" height="7" rx="2"/>`).join("")}
 <rect x="-12" y="-18" width="50" height="36" rx="8"/>
 <rect x="-8" y="-14" width="28" height="28" rx="3" fill="${paper}"/>
 <path d="M-2-14v28M6-14v28M14-14v28" stroke="${ink}" stroke-width="3"/>
 <path d="M26-9V9m5-18V9" stroke="${paper}" stroke-width="2" opacity=".7"/>
 </g>`;
}
export function box(x: number, y: number, w: number, h: number, color: string, dashed = false) {
  return `<rect x="${x - w / 2}" y="${y - h / 2}" width="${w}" height="${h}" fill="none" stroke="${color}" stroke-width="2.5" ${dashed ? 'stroke-dasharray="5 4"' : ""}/>`;
}
