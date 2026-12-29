import type { Vec2 } from "../iso";

/**
 * Recovery: backups go to a vault on a schedule. When the data is lost, everything written
 * since the last backup is gone: up to one backup interval (RPO). The restore takes data size
 * / restore rate: 500 GB at 100 Mbps is 40,000 s, about 11 hours (RTO).
 */
export const RESTORE = {
  dataGb: 500,
  /** Minutes between backups. */
  intervals: [60, 15, 4] as const,
  start: 0,
  rates: [100, 1000] as const,
  fast: false,
  /** The loss comes at this minute of the hour on the ruler: just before a backup. */
  lossMinute: 59,
  minutes: 60,
  /** Restore cells on the database top. */
  cells: 10,
} as const;

export function restore(intervalIndex: number, fast: boolean) {
  const i = Math.max(0, Math.min(RESTORE.intervals.length - 1, intervalIndex));
  const minutes = RESTORE.intervals[i] ?? 60;
  const rate = RESTORE.rates[fast ? 1 : 0];
  return {
    intervalS: minutes * 60,
    /** The most data that can be lost, in seconds of writes. */
    rpoS: minutes * 60,
    rate,
    /** Seconds to copy the data back. */
    rtoS: (RESTORE.dataGb * 8000) / rate,
    /** Minutes of writes lost at the loss on the ruler. */
    lostMinutes: RESTORE.lossMinute - lastBackup(minutes),
  };
}

/** The last backup minute before the loss. */
export function lastBackup(interval: number): number {
  return Math.floor(RESTORE.lossMinute / interval) * interval;
}

/** World layout: the database, the vault, the ruler of one hour along the front. */
export const RESTORE_LAYOUT = {
  board: { w: 226, d: 112 },
  db: { x: 22, y: 18, w: 44, d: 44 },
  vault: { x: 146, y: 16, w: 58, d: 48 },
  ruler: { x0: 20, x1: 206, y: 84, d: 8 },
  backup: 30,
  restore: 46,
} as const;

/** Minutes with a backup pad on the ruler: each multiple of an interval choice. */
export function backupPads(): number[] {
  return Array.from({ length: RESTORE.minutes + 1 }, (_, m) => m).filter((m) =>
    RESTORE.intervals.some((interval) => m % interval === 0),
  );
}

/** Plan rectangle of a restore lamp in the bar in front of the database. */
export function barCell(i: number) {
  const { db } = RESTORE_LAYOUT;
  return { x: db.x + 2 + i * 4.2, y: db.y + db.d + 8, w: 3.4, d: 5 };
}

/** Plan rectangle of minute cell m (0 to 59) on the ruler. */
export function minuteCell(m: number) {
  const { ruler } = RESTORE_LAYOUT;
  const pitch = (ruler.x1 - ruler.x0) / RESTORE.minutes;
  return { x: ruler.x0 + m * pitch, y: ruler.y, w: pitch - 0.6, d: ruler.d };
}

export function restoreLanes(): Record<"backup" | "restore", Vec2[]> {
  const { db, vault } = RESTORE_LAYOUT;
  return {
    backup: [
      [db.x + db.w + 3.2, RESTORE_LAYOUT.backup],
      [vault.x - 3.2, RESTORE_LAYOUT.backup],
    ],
    restore: [
      [vault.x - 3.2, RESTORE_LAYOUT.restore],
      [db.x + db.w + 3.2, RESTORE_LAYOUT.restore],
    ],
  };
}
