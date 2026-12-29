import { expect, it } from "vitest";

import { initial, kvBytes, serve } from "./model";

it("moves 512 MiB on a decimal 16 GB/s link", () => {
  const q = serve({ ...initial, prefill: 3 });
  expect(kvBytes).toBe(536870912);
  expect(q.transferMs).toBeCloseTo(33.554432);
  expect(q.latency).toBeCloseTo(353.554432);
  expect(q.wait).toBeCloseTo(0);
  expect(q.capacity).toBe(25);
});
it("queues at each resource", () => {
  expect(serve(initial).wait).toBeCloseTo(19 * 20);
  const network = serve({ prefill: 4, bandwidth: 8 });
  expect(network.bottleneck).toBe("Link");
  expect(network.wait).toBeCloseTo(39 * (network.transferMs - 50));
  expect(serve({ ...initial, prefill: 6 }).wait).toBeCloseTo(19 * 100);
});
