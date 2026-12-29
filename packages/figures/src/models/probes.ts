import type { Vec2 } from "../iso";

/**
 * Observability: an API host asks its database for 60,000 disk operations a second, but the
 * disk allows 50,000. The disk is full and its queue grows, while the CPU runs at 40%. With
 * one CPU graph the fault is hidden (and an autoscaler on CPU at a 70% target never starts).
 * With a graph for each resource, the disk shows the limit.
 */
export const PROBES = {
  iops: 50_000,
  demand: 60_000,
  cpu: 0.4,
  memory: 0.55,
  network: 0.2,
  scaleTarget: 0.7,
  /** One CPU graph in the still frame. */
  start: false,
  cells: 8,
} as const;

export const RESOURCES = ["network", "cpu", "disk", "memory"] as const;
export type Resource = (typeof RESOURCES)[number];

export function probes(all: boolean) {
  const use: Record<Resource, number> = {
    network: PROBES.network,
    cpu: PROBES.cpu,
    memory: PROBES.memory,
    disk: Math.min(1, PROBES.demand / PROBES.iops),
  };
  return {
    all,
    use,
    /** Disk operations each second that wait for the disk. */
    waiting: Math.max(0, PROBES.demand - PROBES.iops),
    /** The panel shows the limit only with a graph for the disk. */
    found: all,
    /** An autoscaler on CPU starts only above its target. */
    scales: PROBES.cpu > PROBES.scaleTarget,
  };
}

/** World layout: the panel along the back, the four resources along the front. */
export const PROBES_LAYOUT = {
  board: { w: 222, d: 104 },
  panel: { x: 8, y: 8, w: 200, d: 26 },
  parts: {
    network: { x: 12, y: 56, w: 26, d: 22 },
    cpu: { x: 56, y: 50, w: 32, d: 32 },
    disk: { x: 116, y: 50, w: 46, d: 32 },
    memory: { x: 186, y: 50, w: 14, d: 34 },
  },
  lane: 64,
  back: 72,
} as const;

/** Plan x of the probe of a resource (and the center of its meter). */
export function probeX(r: Resource): number {
  const part = PROBES_LAYOUT.parts[r];
  return part.x + part.w / 2;
}

/** Plan rectangle of meter cell i of a resource on the panel. */
export function meterCell(r: Resource, i: number) {
  const { panel } = PROBES_LAYOUT;
  const cx = probeX(r);
  return { x: cx - 14 + i * 3.6, y: panel.y + 7, w: 2.8, d: 12 };
}

/** The probe of a resource: from its back side to the panel. */
export function probeRoute(r: Resource): Vec2[] {
  const { panel } = PROBES_LAYOUT;
  const part = PROBES_LAYOUT.parts[r];
  const x = probeX(r);
  return [
    [x, part.y - 3.2],
    [x, panel.y + panel.d + 3.2],
  ];
}

/** Request lanes: network to CPU to disk, and the answers back. */
export function probeLanes(): Record<"in" | "out", Vec2[]> {
  const { network: n, cpu, disk } = PROBES_LAYOUT.parts;
  const L = PROBES_LAYOUT;
  return {
    in: [
      [n.x + n.w + 3.2, L.lane],
      [cpu.x - 3.2, L.lane],
      [cpu.x + cpu.w + 3.2, L.lane],
      [disk.x - 3.2, L.lane],
    ],
    out: [
      [disk.x - 3.2, L.back],
      [cpu.x + cpu.w + 3.2, L.back],
      [cpu.x - 3.2, L.back],
      [n.x + n.w + 3.2, L.back],
    ],
  };
}
