/** Depth worlds, in the order the map shows them. */
export const worlds: ReadonlyArray<{ id: string; name: string; focus: string }> = [
  { id: "signal", name: "Signal", focus: "First server, capacity and cost" },
  { id: "metal", name: "Metal", focus: "One node, a VPS, racks and the datacenter" },
  { id: "cache", name: "Cache", focus: "Caches, CDNs and the edge" },
  { id: "wire", name: "Wire", focus: "Networking and protocols" },
  { id: "scale", name: "Scale", focus: "Load balancing, sharding and partitioning" },
  { id: "queue", name: "Queue", focus: "Async work, messaging and streams" },
  { id: "store", name: "Store", focus: "Storage engines and databases" },
  { id: "quorum", name: "Quorum", focus: "Replication, consistency and consensus" },
  { id: "guard", name: "Guard", focus: "Timeouts, retries, breakers and recovery" },
  { id: "watch", name: "Watch", focus: "Observability, deploys and operations" },
  { id: "lock", name: "Lock", focus: "Security and identity" },
  { id: "flow", name: "Flow", focus: "Batch, streams and analytics" },
  { id: "chain", name: "Chain", focus: "Payments and ledgers" },
  { id: "model", name: "Model", focus: "Machine learning systems" },
  { id: "agent", name: "Agent", focus: "LLM and agent systems" },
  { id: "fabric", name: "Fabric", focus: "GPU setups" },
  { id: "light", name: "Light", focus: "Light in glass, air and vacuum" },
  { id: "pixel", name: "Pixel", focus: "Frontend and mobile systems" },
];

export function worldName(id: string): string {
  return worlds.find((world) => world.id === id)?.name ?? id.charAt(0).toUpperCase() + id.slice(1);
}
