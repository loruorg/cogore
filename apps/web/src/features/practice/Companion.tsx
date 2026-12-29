import { useEffect, useRef } from "react";
import { quietOn } from "../../lib/quiet";
import { mountCompanion } from "../companion";

export function Companion({ state }: { state: "right" | "wrong" | "combo" | "win" }) {
  const element = useRef<HTMLSpanElement>(null);
  const size = state === "win" ? 72 : 46;
  useEffect(() => {
    if (!element.current || quietOn()) return;
    const companion = mountCompanion(element.current, { size });
    companion.play(state);
    const { stop } = companion;
    addEventListener("keydown", stop, true);
    addEventListener("pointerdown", stop, true);
    return () => {
      removeEventListener("keydown", stop, true);
      removeEventListener("pointerdown", stop, true);
      stop();
    };
  }, [size, state]);
  return (
    <span
      className="practice-companion game-part"
      ref={element}
      aria-hidden="true"
      style={{ width: size, height: size }}
    />
  );
}
