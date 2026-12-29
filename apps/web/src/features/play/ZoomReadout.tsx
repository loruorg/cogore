import type { BoardModel } from "@cogore/board";
import { useCallback, useSyncExternalStore } from "react";

/** The zoom level in percent. It re-renders only when the rounded number changes. */
export function ZoomReadout({ model, label }: { model: BoardModel; label: string }) {
  const percent = useSyncExternalStore(
    useCallback((notify: () => void) => model.camera.subscribe(notify), [model]),
    () => Math.round(model.camera.peek().zoom * 100),
    () => 100,
  );
  return (
    <span className="play-zoom-value tabular" title={label}>
      {percent}%
    </span>
  );
}
