import { useEffect, useState } from "react";
import type { Translate } from "../../lib/i18n";

const key = "cogore:drill-clock";
const saved = () => {
  try {
    return localStorage.getItem(key) !== "off";
  } catch {
    return true;
  }
};
export const clockText = (ms: number) => {
  const seconds = Math.floor(ms / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
};

/** A line that fills at interview pace and then rests. Nothing happens at the end of it. */
export function Clock({ since, stopped, t }: { since: number; stopped?: number; t: Translate }) {
  const [shown, setShown] = useState(true);
  const [now, setNow] = useState(since);
  useEffect(() => setShown(saved()), []);
  useEffect(() => {
    if (stopped !== undefined || !shown) return;
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [stopped, shown]);
  const toggle = () => {
    try {
      localStorage.setItem(key, shown ? "off" : "on");
    } catch {
      // Private mode: the choice holds for this page.
    }
    setShown(!shown);
  };
  const spent = stopped ?? Math.max(0, now - since);
  return (
    <div className="drill-clock">
      {shown && (
        <>
          <span className="drill-clock-line" aria-hidden="true">
            <span style={{ transform: `scaleX(${Math.min(1, spent / 90_000)})` }} />
          </span>
          <span className="tabular" role="timer" aria-live="off">
            {clockText(spent)}
          </span>
        </>
      )}
      <button
        className="btn btn-text"
        type="button"
        title={t("drills.clock.note")}
        onClick={toggle}
      >
        {shown ? t("drills.clock.hide") : t("drills.clock.show")}
      </button>
    </div>
  );
}
