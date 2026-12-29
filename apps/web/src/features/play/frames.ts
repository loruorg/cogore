import type { PartGauge } from "@cogore/schema";
import type { GaugeFrameMessage } from "@cogore/sim";

export function frameMetrics(frame: GaugeFrameMessage, ids: string[]) {
  const view = new DataView(frame.gauges),
    states: PartGauge["state"][] = [
      "ready",
      "busy",
      "saturated",
      "failed",
      "starting",
      "breakerOpen",
      "halfOpen",
    ];
  return new Map(
    ids.slice(0, frame.partCount).map((id, index) => {
      const at = index * 7;
      return [
        id,
        {
          cpu: view.getUint8(at),
          ram: view.getUint8(at + 1),
          disk: view.getUint8(at + 2),
          queue: view.getUint16(at + 3, true),
          err: view.getUint8(at + 5),
          state: states[view.getUint8(at + 6)] ?? "ready",
        },
      ];
    }),
  );
}
