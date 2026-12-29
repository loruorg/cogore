import type { PartSpec } from "@cogore/schema";
import { useEffect, useState } from "react";
import { type Translate, useMessages } from "../../lib/i18n";
import { metricValue } from "../../lib/metrics";
import { partInfo, partLine, partTitle } from "../../lib/part-text";
import type { BoardApi } from "../board/Board";
import { partGlyph } from "./part-glyphs";
import type { TrayCost } from "./situation-data";

export { shortHelp } from "../../lib/part-text";

/** The cost line of a dock card: what the part adds to the bill. */
export function trayCostText(cost: TrayCost, t: Translate): string {
  switch (cost.kind) {
    case "host":
      return cost.host === "vps" ? t("play.tray.inHost") : t("play.tray.inServer");
    case "hostOrPrice":
      return t("play.tray.hostOrPrice", { price: metricValue("cost", cost.usd) });
    case "price":
      return t("play.tray.price", { price: metricValue("cost", cost.usd) });
    case "usage":
      return t("play.tray.usage");
    default:
      return t("play.tray.free");
  }
}

/** The parts this level allows, as cards: drag one onto the board, or tap it. */
export function Tray({
  parts,
  api,
  disabled,
  attention,
  onAdded,
  catalog = [],
  costs = {},
}: {
  parts: readonly string[];
  api: { current: BoardApi | null };
  disabled: boolean;
  attention: boolean;
  onAdded?: (id: string) => void;
  catalog?: readonly PartSpec[];
  /** What each part adds to the bill on this level. */
  costs?: Readonly<Record<string, TrayCost>>;
}) {
  const { t } = useMessages();
  // The card under the pointer lifts while the player drags its part to the board.
  const [lifted, setLifted] = useState<string | null>(null);
  useEffect(() => {
    if (!lifted) return;
    const drop = () => setLifted(null);
    window.addEventListener("pointerup", drop);
    window.addEventListener("pointercancel", drop);
    return () => {
      window.removeEventListener("pointerup", drop);
      window.removeEventListener("pointercancel", drop);
    };
  }, [lifted]);
  return (
    <div className="tray" data-board-add>
      <ul className="tray-parts">
        {parts.map((type, index) => {
          const spec = catalog.find((part) => part.id === type);
          const cost = costs[type];
          const name = partTitle(t, type);
          const info = partInfo(t, type);
          const line = partLine(t, type);
          return (
            <li key={type}>
              <button
                className="tray-part"
                type="button"
                data-part-type={type}
                disabled={disabled}
                data-attention={attention && index === 0 ? "true" : undefined}
                data-lifted={lifted === type || undefined}
                aria-label={name}
                aria-describedby={`tray-help-${type}`}
                onPointerDown={(event) => {
                  if (event.button === 0) setLifted(type);
                  api.current?.drag(type, event.nativeEvent);
                }}
                onClick={() => {
                  const id = api.current?.add(type);
                  if (id) onAdded?.(id);
                }}
              >
                <span className="tray-glyph" aria-hidden="true">
                  <svg viewBox="0 0 24 24" aria-hidden="true">
                    <path d={partGlyph(spec?.family)} />
                  </svg>
                </span>
                <span className="tray-part-text">
                  <span className="tray-part-name">{name}</span>
                  {line && (
                    <span className="tray-part-help" aria-hidden="true">
                      {line}
                    </span>
                  )}
                  {cost && (
                    <span className="tray-part-cost" data-cost={cost.kind} aria-hidden="true">
                      {trayCostText(cost, t)}
                    </span>
                  )}
                </span>
                <span className="sr-only" id={`tray-help-${type}`}>
                  {[info, cost ? trayCostText(cost, t) : ""].filter(Boolean).join(" ")}
                </span>
                <svg className="tray-part-add" viewBox="0 0 24 24" aria-hidden="true">
                  <path d="M12 6V18M6 12H18" />
                </svg>
              </button>
            </li>
          );
        })}
      </ul>
      <p className="tray-how sr-only">
        <span className="tray-how-touch">{t("play.trayTouch")}</span>
        <span className="tray-how-mouse">{t("play.trayMouse")}</span>
      </p>
    </div>
  );
}
