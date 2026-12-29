import { short } from "../kit/format";
import { decoder, initial } from "./model";

export function maps(input: typeof initial, selected: number, live = false) {
  const { parts, params, flops } = decoder(input);
  const tag = live ? "button" : "div";
  return (
    `<div data-head><b>Decoder part</b><span>Weights</span><span>FLOPs/token</span></div>` +
    parts
      .map(
        (p, i) =>
          `<${tag} data-part="${i}" ${live ? `type="button" aria-pressed="${i === selected}"` : ""}>
 <b>${p.name}</b>
 <span>${short(p.params)}<i style="transform:scaleX(${p.params / params})"></i></span>
 <span>${short(p.flops)}<i style="transform:scaleX(${p.flops / flops})"></i></span>
 </${tag}>`,
      )
      .join("") +
    `<div data-head><b>Total</b><b>${short(params)}</b><b>${short(flops)}</b></div>`
  );
}
export function text(input: typeof initial, selected: number) {
  const { parts, params, flops, passed } = decoder(input);
  const row = parts[selected];
  if (!row) return "";
  return `<p>${row.name} · ${((100 * row.params) / params).toFixed(1)}% of weights · ${((100 * row.flops) / flops).toFixed(1)}% of work</p>
 <small>${row.formula} = ${short(row.params || row.flops)} ${row.params ? "weights" : "FLOPs per token"}</small>
 <p data-lab-solved="${passed}">${passed ? "✓ Attention now does more work. It adds no weights." : "Feed-forward layers do more work. Increase the token count."}</p>`;
}
export const note = "Training estimate for 32 layers with tied embeddings.";
export const still = () =>
  `<div class="lab-parameter-map-scene"><div class="lab-parameter-map-maps">${maps(initial, 3)}</div><p>4,096 tokens · Width 4,096 · Four queries per key</p>${text(initial, 3)}<small>${note}</small></div>`;
