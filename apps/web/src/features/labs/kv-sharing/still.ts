import { budget, cache, heads, type Mode } from "./model";
export const initial = { mode: "GQA" as Mode, tokens: 32768, group: 8 };
export function diagram({ mode, tokens, group }: typeof initial) {
  const { banks, fan, perToken, bytes, limit, fits } = cache(mode, tokens, group);
  const wires = Array.from({ length: heads }, (_, i) => {
    const x = 10 + 20 * i,
      end = fan * (10 + 20 * Math.floor(i / fan));
    return `<rect x="${x - 7}" y="0" width="14" height="22" rx="3" fill="currentColor"/><path d="M${x} 24C${x} 96 ${end} 70 ${end} 140" stroke="currentColor" opacity=".65" stroke-width="2" fill="none"/>`;
  }).join("");
  const blocks = Array.from({ length: banks }, (_, i) => {
    const x = ((i + 0.5) * 640) / banks,
      w = Math.min(140, 20 * fan - 5);
    return `<rect x="${x - w / 2}" y="140" width="${w}" height="17" rx="3" fill="currentColor"/><rect x="${x - w / 2}" y="162" width="${mode === "Latent" ? w / 8 : w}" height="17" rx="3" fill="var(--silk-muted)"/>`;
  }).join("");
  return `<div><small>32 query heads · One layer</small><svg viewBox="0 0 640 180" aria-hidden="true">${wires}${blocks}</svg>
 <small>${mode === "Latent" ? "Shared latent · 512 values + 64 for position" : `${banks} key/value ${banks === 1 ? "pair" : "pairs"} · ${fan} ${fan === 1 ? "head" : "heads"} per pair`}</small></div>
 <div class="lab-readouts"><dl><div><dt>Per token</dt><dd>${perToken / 1024} KiB</dd></div><div><dt>Cache in use</dt><dd>${(bytes / 2 ** 30).toFixed(2)} GiB</dd></div></dl></div>
 <div class="lab-kv-sharing-cap"><i style="transform:scaleX(${Math.min(1, bytes / budget)})" data-state="${bytes > budget ? "bad" : "good"}"></i></div>
 <p data-lab-solved="${fits}" data-state="${fits ? "good" : "bad"}">${fits ? "✓ Fits" : bytes > budget ? "× Over budget" : "× Too short"} · Limit ${limit.toLocaleString("en-US")} tokens</p>`;
}
export const note = "32 layers · Head width 128 · 2 bytes per value";
export const still = () =>
  `<div class="lab-kv-sharing-scene"><p>GQA · 32,768 tokens</p>${diagram(initial)}<p>With four pairs, eight heads share each pair. The cache falls to 2 GiB.</p><small>${note}</small></div>`;
