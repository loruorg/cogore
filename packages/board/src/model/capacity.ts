import type { PartSpec } from "@cogore/schema";

export type CapacityUnit = "reads" | "writes" | "requests";
/** What one part can serve per second at full CPU. */
export interface PartCapacity {
  /** Operations per second, all replicas together. */
  rate: number;
  unit: CapacityUnit;
}

/** A number setting of a part, or its catalog default, or `fallback`. */
export function partSetting(
  props: Readonly<Record<string, unknown>>,
  key: string,
  spec: PartSpec | undefined,
  fallback: number,
): number {
  const own = props[key];
  if (typeof own === "number" && Number.isFinite(own)) return own;
  const prop = spec?.props[key];
  return prop?.type === "number" ? prop.default : fallback;
}

/**
 * What one part can serve per second at full CPU, from its settings and its catalog entry.
 * The laws follow the simulator part model: a service, load balancer or edge function serves
 * `vcpu × replicas × 1000 / cpuMs` requests; a database serves `vcpu × replicas × readsPerVcpu`
 * reads (or `writesPerVcpu` writes when most traffic writes); a cache, CDN or DNS serves
 * `vcpu × replicas × opsPerSecond` requests. Null for parts whose limit is not a plain rate
 * (clients, zones, queues, external services).
 */
export function partCapacity(
  spec: PartSpec | undefined,
  props: Readonly<Record<string, unknown>>,
  readRatio = 1,
): PartCapacity | null {
  if (!spec) return null;
  const vcpu = partSetting(props, "vcpu", spec, spec.capacity.vcpu);
  const replicas = Math.max(1, partSetting(props, "replicas", spec, 1));
  const cores = vcpu * replicas;
  let rate: number, unit: CapacityUnit;
  switch (spec.behaviour) {
    case "service":
    case "lb":
    case "edge_fn": {
      const cpuMs = partSetting(props, "cpuMs", spec, spec.latency.median);
      if (!(cpuMs > 0)) return null;
      rate = (cores * 1000) / cpuMs;
      unit = "requests";
      break;
    }
    case "sql_db":
    case "kv_db": {
      const reads = readRatio >= 0.5;
      rate = cores * partSetting(props, reads ? "readsPerVcpu" : "writesPerVcpu", spec, 15_000);
      unit = reads ? "reads" : "writes";
      break;
    }
    case "cache":
    case "cdn":
    case "dns":
      rate = cores * spec.capacity.opsPerSecond;
      unit = "requests";
      break;
    default:
      return null;
  }
  return Number.isFinite(rate) && rate > 0 ? { rate, unit } : null;
}
