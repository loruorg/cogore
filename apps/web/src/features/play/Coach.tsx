import type { BoardModel } from "@cogore/board";
import { useEffect, useId, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { useMessages } from "../../lib/i18n";
import type { BoardApi } from "../board/Board";
import { reducedMotion } from "./Count";
import { StateGlyph } from "./Situation";
import type { Tutorial } from "./tutorials";

type Guide = { ax: number; ay: number; bx: number; by: number; fx: number; fy: number };

/** The part the first step asks for: its name and glyph, for the ghost card. */
export interface CoachPart {
  name: string;
  glyph: string;
}

/**
 * The coach card of a guided level: the cause in one line, then numbered steps
 * that tick when done, and Skip. While the first step is open, the target trace glows and a
 * ghost card moves from the dock card to the trace. With reduced motion a still arrow points
 * at the trace.
 */
export function Coach({
  tutorial,
  done,
  guide,
  api,
  model,
  skip,
  cause,
  part,
}: {
  tutorial: Tutorial;
  /** Ids of the finished steps. */
  done: ReadonlySet<string>;
  /** Draw the glow and the ghost (the first step is open and the board is free). */
  guide: boolean;
  api?: { current: BoardApi | null };
  model?: BoardModel;
  /** Without a skip (no JavaScript yet), the Skip control is not drawn. */
  skip?: () => void;
  /** Why the level needs the fix: "2,000 req/s reach Postgres. It answers about 1,000." */
  cause?: string | null;
  part?: CoachPart | null;
}) {
  const { t } = useMessages();
  const titleId = useId();
  const current = tutorial.steps.find((step) => !done.has(step.id))?.id;
  return (
    <>
      <aside className="coach-card" aria-labelledby={titleId}>
        <div className="coach-head">
          <h2 id={titleId}>{t("play.guide.title")}</h2>
          {skip && (
            <button className="btn btn-text coach-skip" type="button" onClick={skip}>
              {t("play.guide.skip")}
            </button>
          )}
        </div>
        {cause && (
          <p className="coach-cause">
            <StateGlyph state="hot" />
            <span>{cause}</span>
          </p>
        )}
        <ol>
          {tutorial.steps.map((step, index) => {
            const finished = done.has(step.id);
            return (
              <li
                key={step.id}
                data-state={finished ? "done" : step.id === current ? "now" : "next"}
                aria-current={step.id === current ? "step" : undefined}
              >
                <span className="coach-number" aria-hidden="true">
                  {finished ? <Icon name="pass" /> : index + 1}
                </span>
                <span className="coach-step">
                  {t(step.text)}
                  {finished && <span className="sr-only">. {t("play.guide.done")}</span>}
                </span>
              </li>
            );
          })}
        </ol>
      </aside>
      {guide && api && model && (
        <CoachGuide trace={tutorial.trace} api={api} model={model} part={part ?? null} />
      )}
    </>
  );
}

/** A point on the quadratic curve from a over c to b. */
const curve = (a: number, c: number, b: number, k: number) =>
  (1 - k) * (1 - k) * a + 2 * (1 - k) * k * c + k * k * b;

/** The glow on the target trace and the ghost card from the first dock card to it. */
function CoachGuide({
  trace,
  api,
  model,
  part,
}: {
  trace: string;
  api: { current: BoardApi | null };
  model: BoardModel;
  part: CoachPart | null;
}) {
  const [at, setAt] = useState<Guide | null>(null);
  const frame = useRef(0);
  const ghost = useRef<HTMLSpanElement>(null);
  const ring = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    const measure = () => {
      cancelAnimationFrame(frame.current);
      frame.current = requestAnimationFrame(() => {
        const segment = api.current?.traceSegment(trace);
        const card = document.querySelector(".play-dock .tray-part")?.getBoundingClientRect();
        if (!segment || !card || card.width === 0) {
          setAt(null);
          return;
        }
        const next = {
          ax: segment.a.x,
          ay: segment.a.y,
          bx: segment.b.x,
          by: segment.b.y,
          fx: card.left + Math.min(24, card.width / 2),
          fy: card.top + card.height / 2,
        };
        setAt((value) =>
          value &&
          Object.entries(next).every(
            ([key, item]) => Math.abs(value[key as keyof Guide] - item) < 0.5,
          )
            ? value
            : next,
        );
      });
    };
    measure();
    const stopCamera = model.camera.subscribe(measure);
    const stopScene = model.scene.revision.subscribe(measure);
    const observer = new ResizeObserver(measure);
    const stage = document.querySelector(".game");
    if (stage) observer.observe(stage);
    window.addEventListener("resize", measure);
    // The board may still be flying to its first fit.
    const late = setTimeout(measure, 900);
    return () => {
      cancelAnimationFrame(frame.current);
      clearTimeout(late);
      stopCamera();
      stopScene();
      observer.disconnect();
      window.removeEventListener("resize", measure);
    };
  }, [api, model, trace]);
  const mx = at ? (at.ax + at.bx) / 2 : 0,
    my = at ? (at.ay + at.by) / 2 : 0;
  // The ghost lifts off the dock card, arcs to the trace, drops and fades.
  useEffect(() => {
    if (!at || reducedMotion()) return;
    const element = ghost.current,
      target = ring.current;
    if (!element || !target) return;
    const cx = (at.fx + mx) / 2,
      cy = Math.min(at.fy, my) - Math.max(60, Math.abs(at.fy - my) * 0.35);
    const frames: Keyframe[] = [
      { offset: 0, opacity: 0, transform: `translate(${at.fx}px, ${at.fy}px) scale(0.9)` },
      { offset: 0.1, opacity: 1, transform: `translate(${at.fx}px, ${at.fy - 6}px) scale(1.04)` },
    ];
    for (let step = 1; step <= 10; step++) {
      const k = step / 10;
      frames.push({
        offset: 0.1 + k * 0.5,
        opacity: 1,
        transform: `translate(${curve(at.fx, cx, mx, k)}px, ${curve(at.fy - 6, cy, my, k)}px) scale(1.04)`,
        easing: "linear",
      });
    }
    frames.push(
      { offset: 0.7, opacity: 1, transform: `translate(${mx}px, ${my}px) scale(0.94)` },
      { offset: 0.86, opacity: 0, transform: `translate(${mx}px, ${my}px) scale(0.9)` },
      { offset: 1, opacity: 0, transform: `translate(${mx}px, ${my}px) scale(0.9)` },
    );
    const move = element.animate(frames, {
      duration: 2400,
      iterations: 2,
      easing: "cubic-bezier(0.65, 0, 0.35, 1)",
    });
    const pulse = target.animate(
      [
        { offset: 0, opacity: 0, transform: "translate(-50%, -50%) scale(0.4)" },
        { offset: 0.66, opacity: 0, transform: "translate(-50%, -50%) scale(0.4)" },
        { offset: 0.7, opacity: 0.9, transform: "translate(-50%, -50%) scale(0.6)" },
        { offset: 0.95, opacity: 0, transform: "translate(-50%, -50%) scale(1.8)" },
        { offset: 1, opacity: 0, transform: "translate(-50%, -50%) scale(1.8)" },
      ],
      { duration: 2400, iterations: 2 },
    );
    // Loops stop while the tab is hidden.
    const visibility = () => {
      for (const item of [move, pulse]) document.hidden ? item.pause() : item.play();
    };
    document.addEventListener("visibilitychange", visibility);
    return () => {
      document.removeEventListener("visibilitychange", visibility);
      move.cancel();
      pulse.cancel();
    };
  }, [at, mx, my]);
  if (!at) return null;
  return (
    <div className="coach-guide" aria-hidden="true">
      <span ref={ring} className="coach-ring" style={{ left: `${mx}px`, top: `${my}px` }} />
      <span ref={ghost} className="coach-ghost">
        <span className="coach-ghost-card">
          <svg className="coach-ghost-glyph" viewBox="0 0 24 24" aria-hidden="true">
            <path d={part?.glyph ?? "M7 4H17L20 7V17L17 20H7L4 17V7Z"} />
          </svg>
          {part && <span className="coach-ghost-name">{part.name}</span>}
        </span>
        <svg className="coach-hand" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M9 11V5.5a1.5 1.5 0 0 1 3 0V10m0-1.5a1.5 1.5 0 0 1 3 0V11m0-1a1.5 1.5 0 0 1 3 0v4.5c0 3.6-2.4 6.5-6 6.5-2.4 0-3.9-1-5.2-2.8L4.6 14.6a1.5 1.5 0 0 1 2.3-1.9L9 15" />
        </svg>
      </span>
      <span
        className="coach-arrow"
        style={{
          left: `${mx}px`,
          top: `${my}px`,
          // Below the link: the board draws the link label above it.
          transform: "translate(-50%, 14px)",
        }}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M12 21V4M5 11L12 4L19 11" />
        </svg>
      </span>
    </div>
  );
}
