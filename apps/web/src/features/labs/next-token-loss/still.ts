import { percent } from "../kit/format";
import { gradient, lossOf, prompt, softmax, start, target, tokens } from "./model";

export function picture(scores: readonly number[]) {
  const shares = softmax(scores),
    loss = lossOf(shares),
    pulls = gradient(shares);
  const bars = tokens
    .map((name, i) => {
      const p = shares[i] ?? 0;
      const g = pulls[i] ?? 0;
      return `<div data-token="${name}" ${i === target ? "data-target" : ""}><b>${name}</b><span><i style="transform:scaleX(${p})"></i></span><b>${percent(p, 1)}</b><span>${g > 0 ? "+" : ""}${g.toFixed(2)}</span></div>`;
    })
    .join("");
  const cost = Math.min(1, loss / 9);
  return `<div class="lab-next-token-loss" data-lab-solved="${loss < 0.1}">
 <p>${prompt} <b>${tokens[target]}</b></p>
 <div data-keys><span>Token</span><span>Probability</span><span>Gradient</span></div>
 ${bars}
 <div data-cost><span>Loss</span><strong>${loss.toFixed(3)} nats</strong></div>
 <div data-scale><i style="transform:scaleX(${cost})"></i></div>
 <div data-end><span>0 nats</span><span>Perplexity ${Math.exp(loss).toFixed(1)}</span><span>9 nats</span></div>
 <p>${loss < 0.1 ? "✓ The true token has over 90% of the probability. Its gradient is near zero." : loss > 2 ? "The model gives the true token little probability. Each drop makes the loss larger." : "A step raises the score of disk and lowers the other scores."}</p></div>`;
}
export const still = () => picture(start);
