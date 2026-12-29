import type { CSSProperties } from "react";
import { decadeLabel, decades, type LogDomain, majorDecade } from "./scale";

/**
 * Marks at every power of ten of a log domain. Narrow axes keep only the labels at 1, 1,000,
 * 1M (or 1 ns, 1 µs, 1 ms); the other marks stay as ticks.
 */
export function LogAxis({ domain, unit }: { domain: LogDomain; unit: string }) {
  const powers = decades(domain);
  const span = Math.max(1, domain.hi - domain.lo);
  // An end of the axis keeps its label when no labeled mark is near it.
  const keep = (power: number) =>
    (power === domain.lo || power === domain.hi) &&
    !majorDecade(power) &&
    !powers.some((other) => majorDecade(other) && Math.abs(other - power) <= 1);
  return (
    <div className="pz-axis-box">
      <div className="pz-axis" data-count={powers.length}>
        {powers.map((power, index) => (
          <span
            key={power}
            className="pz-axis-mark"
            data-major={majorDecade(power) || undefined}
            data-keep={keep(power) || undefined}
            data-edge={index === 0 ? "start" : index === powers.length - 1 ? "end" : undefined}
            style={{ "--at": (power - domain.lo) / span } as CSSProperties}
          >
            <span className="pz-axis-label tabular">{decadeLabel(power, unit)}</span>
          </span>
        ))}
      </div>
    </div>
  );
}
