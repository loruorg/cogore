import type { BoardSnapshot } from "@cogore/schema";

/** Editor data only. It does not claim support for a physical simulation law. */
export function physicsBoard(): BoardSnapshot {
  return {
    schema: 1,
    catalogVersion: "1",
    priceTable: "2026-10",
    parts: ["a", "b"].map((id, index) => ({
      id,
      type: "svc.api.fast",
      x: index * 320,
      y: 48,
      parent: "region",
      locked: false,
      props: { region: index ? "us-east" : "eu-west" },
    })),
    zones: [
      {
        id: "region",
        type: "zone.region",
        x: -48,
        y: -48,
        w: 560,
        h: 256,
        parent: null,
        locked: false,
        props: { region: "eu-central" },
      },
    ],
    connections: [
      {
        id: "wire",
        from: { node: "a", port: "out" },
        to: { node: "b", port: "in" },
        protocol: "http2",
        bandwidth: "auto",
        latency: "auto",
        tls: true,
        loss: 0,
        timeoutMs: 10000,
        retries: 0,
        backoff: { kind: "exponential", baseMs: 100, maxMs: 30000 },
        jitter: 0.2,
        pool: { maxConnections: 6, idleTimeoutMs: 30000, keepAlive: true },
        dir: "both",
        cut: false,
      },
    ],
  };
}
