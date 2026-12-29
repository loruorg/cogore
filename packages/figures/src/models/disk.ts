import type { Vec2 } from "../iso";

/**
 * Storage: a service writes logs to a local disk with 10 GB free. Kept on the host, the disk
 * fills in free space / write rate (10 GB at 5 MB/s: about 33 minutes), and then writes fail.
 * Shipped off the host, the disk keeps only the last 20 s and the rest goes to object storage.
 */
export const DISK = {
  freeMb: 10_000,
  rates: [1, 5, 20] as const,
  start: 1,
  /** Logs ship off the host in the still frame: false, they stay on the disk. */
  ship: false,
  keepS: 20,
  /** Screen seconds for one real second, so 33 minutes fill in about 6 s. */
  screen: 0.003,
  /** The still frame shows the disk this full (kept on the host). */
  stillFill: 0.75,
  cells: 40,
  coldCells: 24,
} as const;

export function disk(rateIndex: number, ship: boolean) {
  const rate = DISK.rates[Math.max(0, Math.min(DISK.rates.length - 1, rateIndex))] ?? 5;
  return {
    rate,
    ship,
    /** Seconds until the disk is full when the logs stay on it. */
    fullSeconds: DISK.freeMb / rate,
    /** MB on the disk when the logs ship off the host. */
    localMb: rate * DISK.keepS,
  };
}

/** World layout: the service, the local disk, the object store. */
export const DISK_LAYOUT = {
  board: { w: 222, d: 104 },
  service: { x: 12, y: 30, w: 32, d: 32 },
  drive: { x: 64, y: 18, w: 66, d: 60 },
  cold: { x: 158, y: 28, w: 48, d: 44 },
  write: 46,
  ship: 48,
} as const;

/** Plan rectangle of flash cell i on the drive (8 x 5) and of cold cell i (6 x 4). */
export function flashCell(i: number) {
  const { drive } = DISK_LAYOUT;
  return { x: drive.x + 6 + (i % 8) * 7, y: drive.y + 8 + Math.floor(i / 8) * 9.4, w: 5.6, d: 7.8 };
}
export function coldCell(i: number) {
  const { cold } = DISK_LAYOUT;
  return { x: cold.x + 5 + (i % 6) * 6.4, y: cold.y + 6 + Math.floor(i / 6) * 8, w: 5, d: 6.4 };
}

export function diskLanes(): Record<"write" | "ship", Vec2[]> {
  const { service: s, drive, cold } = DISK_LAYOUT;
  return {
    write: [
      [s.x + s.w + 3.2, DISK_LAYOUT.write],
      [drive.x - 3.2, DISK_LAYOUT.write],
    ],
    ship: [
      [drive.x + drive.w + 3.2, DISK_LAYOUT.ship],
      [cold.x - 3.2, DISK_LAYOUT.ship],
    ],
  };
}
