/**
 * Waits until each running finite animation and transition of the page ends, for at most
 * 5 seconds. Entrance fades change the text colors, so a contrast check after this reads
 * the final colors. A paused animation never ends, so it does not count.
 */
export async function motionDone(page) {
  await page.evaluate(() =>
    Promise.race([
      Promise.all(
        document
          .getAnimations()
          .filter(
            (motion) =>
              motion.playState === "running" &&
              Number.isFinite(motion.effect?.getComputedTiming().endTime ?? Infinity),
          )
          .map((motion) => motion.finished.catch(() => undefined)),
      ),
      new Promise((resolve) => setTimeout(resolve, 5000)),
    ]).then(() => true),
  );
}
