import type { LessonStatus } from "@cogore/study";
import type { Verdict } from "@cogore/study/placement";
import { type CSSProperties, useLayoutEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import type { Translate } from "../../lib/i18n";
import type { Scope } from "./scope";

/**
 * The path as light. Each row is a module, each piece a lesson, as long as its reading time.
 * A piece gets brighter as the test gets surer, and fills when the lesson is skipped. A
 * module with nothing left to learn joins into one bar. After an answer, lines run from the
 * question to the lessons that the answer said something about.
 */
export interface Trail {
  from: string;
  to: readonly string[];
  /** Steps of `requires` from the question, for the order in which the pieces change. */
  distance: ReadonlyMap<string, number>;
  right: boolean;
}
interface Props {
  scope: Scope;
  verdicts: ReadonlyMap<string, Verdict>;
  /** The state before the test: finished and skipped lessons are not asked. */
  known: ReadonlySet<string>;
  status(id: string): LessonStatus;
  /** The lesson of the question on the screen. */
  current?: string | undefined;
  trail?: Trail | undefined;
  /** At the end every lesson without a skip is open. */
  ended?: boolean;
  t: Translate;
}
type Piece = "skip" | "done" | "open" | "unknown";

export function PathPicture({ scope, verdicts, known, status, current, trail, ended, t }: Props) {
  const root = useRef<HTMLDivElement>(null);
  const [lines, setLines] = useState<{ width: number; height: number; paths: string[] } | null>(
    null,
  );
  const pieceOf = (id: string): Piece => {
    if (known.has(id)) return status(id) === "done" ? "done" : "skip";
    const verdict = verdicts.get(id)?.verdict ?? "unknown";
    return ended && verdict === "unknown" ? "open" : verdict;
  };

  useLayoutEffect(() => {
    const box = root.current;
    if (!box || !trail) {
      setLines(null);
      return;
    }
    const draw = () => {
      const frame = box.getBoundingClientRect();
      const place = (id: string) => {
        const rect = box
          .querySelector(`[data-lesson="${CSS.escape(id)}"]`)
          ?.getBoundingClientRect();
        return rect
          ? { x: rect.x + rect.width / 2 - frame.x, y: rect.y + rect.height / 2 - frame.y }
          : null;
      };
      const start = place(trail.from);
      if (!start) return;
      setLines({
        width: frame.width,
        height: frame.height,
        paths: trail.to.flatMap((id) => {
          const end = place(id);
          if (!end) return [];
          const flat = Math.abs(end.y - start.y) < 4;
          // In one row the line bows over the pieces. Between rows it leaves and lands upright.
          const bend = flat
            ? `C${start.x} ${start.y - 26} ${end.x} ${end.y - 26}`
            : `C${start.x} ${(start.y + end.y) / 2} ${end.x} ${(start.y + end.y) / 2}`;
          return [`M${start.x} ${start.y}${bend} ${end.x} ${end.y}`];
        }),
      });
    };
    draw();
    const watch = new ResizeObserver(draw);
    watch.observe(box);
    return () => watch.disconnect();
  }, [trail]);

  const counts = { skip: 0, open: 0, unknown: 0 };
  const rows = scope.modules.map((module) => {
    const pieces = module.lessons.map((lesson) => ({ lesson, state: pieceOf(lesson.id) }));
    for (const { state } of pieces) counts[state === "done" ? "skip" : state]++;
    const left = pieces.filter(({ state }) => state === "open").length;
    const unsure = pieces.filter(({ state }) => state === "unknown").length;
    return { module, pieces, left, unsure, clear: !left && !unsure };
  });
  const label = t("placement.picture", {
    skipped: counts.skip,
    open: counts.open,
    unsure: counts.unknown,
  });

  return (
    <div
      className="placement-picture"
      ref={root}
      role="img"
      aria-label={label}
      style={{ "--rows": rows.length } as CSSProperties}
    >
      {rows.map(({ module, pieces, left, unsure, clear }) => (
        <div
          className="placement-row"
          key={module.id}
          data-clear={clear}
          data-current={pieces.some(({ lesson }) => lesson.id === current)}
        >
          <span className="placement-name">{module.title}</span>
          <span className="placement-count">
            {clear ? (
              <>
                <Icon name="pass" />
                {t(
                  pieces.some(({ state }) => state === "done")
                    ? "placement.done"
                    : "placement.clear",
                )}
              </>
            ) : unsure ? null : (
              t("placement.toLearn", { count: left })
            )}
          </span>
          <span className="placement-bar">
            {pieces.map(({ lesson, state }) => (
              <span
                key={lesson.id}
                className="placement-piece"
                data-lesson={lesson.id}
                data-state={state}
                data-current={lesson.id === current}
                title={lesson.title}
                style={
                  {
                    flexGrow: lesson.minutes,
                    "--chance": verdicts.get(lesson.id)?.chance.toFixed(2) ?? 0,
                    "--wait": Math.min(6, trail?.distance.get(lesson.id) ?? 6),
                  } as CSSProperties
                }
              />
            ))}
          </span>
        </div>
      ))}
      {lines && (
        <svg
          className="placement-lines"
          viewBox={`0 0 ${lines.width} ${lines.height}`}
          data-right={trail?.right}
          aria-hidden="true"
        >
          {lines.paths.map((path) => (
            <path key={`${trail?.from}${path}`} d={path} pathLength={1} />
          ))}
        </svg>
      )}
    </div>
  );
}
