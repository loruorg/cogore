import { diagram, label } from "../kit/diagram";
import { fabric, rails } from "./model";
export function chip(x: number, y: number, name: string, bright = false) {
  return `<g transform="translate(${x} ${y})"><path d="M-23 8 0 22 23 8 0 -6Z" fill="var(--border)"/><path d="M-22 -3V5L0 18 22 5V-3Z" fill="var(--copper)"/>
 <path d="M0 10V18L22 5V-3Z" fill="var(--mask)" opacity=".5"/><path d="M-22 -3 0 -16 22 -3 0 10Z" fill="${bright ? "var(--silk)" : "var(--mask-raised)"}" stroke="var(--silk)" stroke-linejoin="round"/>
 <path d="M-17 3l4 2m3 2 4 2" stroke="var(--mask)" stroke-width="2"/>${label(0, 2, name, "middle", bright ? "var(--mask)" : "var(--silk)")}</g>`;
}
export function view(routes: number, cut: boolean, print = false) {
  const { paths, blocked, rate, limit } = fabric(routes, cut);
  let art =
    label(160, 17, "Spines", "middle", "var(--silk-muted)") +
    label(68, 17, "Leaves", "middle", "var(--silk-muted)") +
    label(252, 17, "Leaves", "middle", "var(--silk-muted)");
  for (const leaf of [0, 1])
    for (const spine of [0, 1]) {
      const y = 68 + leaf * 100,
        sy = 77 + spine * 82;
      const traffic = paths.find((p) => p.leaf === leaf && p.spine === spine);
      const down = cut && !leaf && !spine;
      const ink =
        traffic && traffic.load > 1
          ? "var(--hot)"
          : traffic
            ? "var(--silk)"
            : "var(--border-strong)";
      art += `<path d="M73 ${y}L160 ${sy} 247 ${y}" stroke="var(--mask-raised)" stroke-width="9" fill="none"/><path d="M73 ${y}L160 ${sy} 247 ${y}" stroke="${down ? "var(--copper)" : ink}" stroke-width="${traffic ? 3 : 2}" fill="none" ${down ? 'stroke-dasharray="4 5"' : ""}/>`;
      if (down)
        art += '<path d="M109 65l15 15m0 -15l-15 15" stroke="var(--hot)" stroke-width="3"/>';
    }
  let endpoints = "";
  paths.forEach(({ leaf, spine, rate }, i) => {
    const y = 42 + (i % 2) * 52 + leaf * 100,
      ly = 68 + leaf * 100,
      sy = 77 + spine * 82;
    const ink = rate === 50 ? "var(--silk)" : "var(--hot)";
    art += `<path d="M18 ${y}L73 ${ly}M247 ${ly}L302 ${y}" stroke="${ink}" stroke-width="2" fill="none"/>`;
    endpoints += `<circle cx="18" cy="${y}" r="15" fill="var(--silk)"/>${label(18, y + 5, i + 1, "middle", "var(--mask)")}<circle cx="302" cy="${y}" r="13" fill="var(--mask-raised)" stroke="var(--copper)"/>${label(302, y + 5, rate === 0 ? "×" : spine ? "B" : "A")}`;
    if (rate > 0)
      art += `<circle data-flow="${i}" cx="0" cy="0" r="4.5" stroke="var(--mask-raised)" stroke-width="1.5" transform="translate(203 ${(ly + sy) / 2})"/>`;
  });
  art += endpoints;
  for (const y of [68, 168]) art += chip(73, y, "") + chip(247, y, "");
  art += chip(160, 77, "A", true) + chip(160, 159, "B", true);
  return diagram(
    "fabric-paths",
    art,
    `Four flows from left to right. Rates in GB/s are ${paths.map((p) => p.rate).join(", ")}.`,
    [
      ["Total", `${rate} GB/s`],
      ["Blocked", String(blocked)],
      ["Slowest", `${Math.min(...paths.map((p) => p.rate))} GB/s`],
    ],
    blocked
      ? "The upper link to A is down. Move its flows to B."
      : rate < limit
        ? cut
          ? "Keep both upper flows on B. Split the lower pair across A and B."
          : "Two flows share 50 GB/s. Split the pair across A and B."
        : cut
          ? "The top pair shares 50 GB/s. Three links now carry all four flows."
          : "Each rail has its own 50 GB/s path. Cut the upper link to A.",
    !blocked && rate === limit,
    print
      ? "Each leaf has two 50 GB/s uplinks. Sending all four flows through A leaves two links idle. Total flow drops from 200 to 100 GB/s."
      : "",
  );
}
export const still = () => view(rails, false, true);
