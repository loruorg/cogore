import { BoardModel, boardSvg, createDocument, cssBoardColors } from "@cogore/board";
import type { BuiltLevel, LevelText, PartSpec } from "@cogore/schema";
import { type CSSProperties, useEffect, useId, useMemo, useRef, useState } from "react";
import type { Translate } from "../../../lib/i18n";
import { Glyph } from "./Glyph";

const colors = { ...cssBoardColors, mask: "transparent" };

/** Runs `draw` on one option's board model, or gives `fallback` when it cannot draw. */
function withBoard<T>(
  level: BuiltLevel,
  catalog: readonly PartSpec[],
  option: string,
  fallback: T,
  draw: (model: BoardModel) => T,
): T {
  const ref = level.spec.choose?.simulate[option]?.board.board;
  const board = ref ? level.boards[ref] : undefined;
  if (!board) return fallback;
  let doc: ReturnType<typeof createDocument> | undefined;
  let model: BoardModel | undefined;
  try {
    doc = createDocument(board);
    model = new BoardModel(doc, new Map(catalog.map((part) => [part.id, part])), level.spec);
    return draw(model);
  } catch {
    return fallback;
  } finally {
    model?.destroy();
    doc?.destroy();
  }
}

const PADDING = 22;

/** The one zoom at which every board fits a box of this size (at most 1.5). */
function sharedZoom(
  shapes: readonly { box: { w: number; h: number } }[],
  width: number,
  height: number,
): number {
  if (shapes.length === 0) return 1;
  return Math.max(
    0.1,
    Math.min(
      1.5,
      ...shapes.map(({ box }) =>
        Math.min((width - 2 * PADDING) / box.w, (height - 2 * PADDING) / box.h),
      ),
    ),
  );
}

/**
 * The Choose answer: one card per option with a small diagram of its board. The
 * cards are a native radio group (arrow keys move the choice). After Check each card shows
 * why its design meets or misses the goals.
 */
export function ChooseCards({
  level,
  words,
  catalog,
  option,
  change,
  disabled,
  checked,
  t,
}: {
  level: BuiltLevel;
  words: LevelText;
  catalog: readonly PartSpec[];
  option: string;
  change: (option: string) => void;
  disabled: boolean;
  /** The option that was checked, or null before Check. */
  checked: string | null;
  t: Translate;
}) {
  const id = useId();
  const grid = useRef<HTMLDivElement>(null);
  // Draw at the size on screen, so the board text keeps its size (server: a fixed size).
  const [size, setSize] = useState<readonly [number, number]>([320, 180]);
  useEffect(() => {
    const node = grid.current?.querySelector(".pz-diagram");
    if (!node) return;
    const observer = new ResizeObserver(([entry]) => {
      const box = entry?.contentRect;
      if (!box || box.width < 80 || box.height < 40) return;
      const width = Math.min(640, Math.round(box.width / 8) * 8);
      const height = Math.round((width * box.height) / box.width);
      setSize((last) => (last[0] === width && last[1] === height ? last : [width, height]));
    });
    observer.observe(node);
    return () => observer.disconnect();
  }, []);
  const choose = level.spec.choose;
  const options = choose?.options ?? [];
  // Every option is drawn at one zoom, so the designs compare at a glance: a bigger design
  // looks bigger. The diagrams take the shape of the tallest board.
  const shapes = useMemo(
    () =>
      options.flatMap((item) =>
        withBoard(level, catalog, item, [], (model) => {
          const box = model.scene.bounds();
          const narrow = Math.min(...[...model.scene.nodes.values()].map((node) => node.w));
          if (!box || !(box.w > 0 && box.h > 0) || !(narrow > 0)) return [];
          return [{ item, box, narrow }];
        }),
      ),
    [options, level, catalog],
  );
  const layout = useMemo(() => {
    // One zoom for all: the diagram takes the shape of the space that all boards need.
    const span = (pick: (box: { w: number; h: number }) => number) =>
      Math.max(1, ...shapes.map(({ box }) => pick(box))) + 120;
    const aspect = span((box) => box.w) / span((box) => box.h);
    const columns = Math.min(2.2, Math.max(1.25, aspect));
    const narrow = Math.min(...shapes.map((shape) => shape.narrow));
    // A part keeps its name from 40 px on screen (the board renderer's rule).
    const wide = narrow * sharedZoom(shapes, 320, 320 / columns) < 40;
    const ratio = wide ? Math.min(4, Math.max(1.25, aspect)) : columns;
    // Rows: the diagram width at which the smallest part is 58 px wide, so names show whole.
    const zoom = 58 / narrow;
    const width = Math.max(
      320,
      ...shapes.map(({ box }) =>
        Math.max(box.w * zoom + 2 * PADDING, (box.h * zoom + 2 * PADDING) * ratio),
      ),
    );
    return { ratio, wide, width: Math.min(640, width) };
  }, [shapes]);
  const pictures = useMemo(() => {
    const [width, height] = size;
    const zoom = sharedZoom(shapes, width, height);
    return new Map(
      options.map((item) => {
        const box = shapes.find((shape) => shape.item === item)?.box;
        const camera = box && {
          zoom,
          x: width / 2 - (box.x + box.w / 2) * zoom,
          y: height / 2 - (box.y + box.h / 2) * zoom,
        };
        const svg = withBoard(level, catalog, item, "", (model) =>
          camera
            ? boardSvg(model, width, height, { camera, colors }).svg
            : boardSvg(model, width, height, { padding: PADDING, colors }).svg,
        );
        return [item, svg] as const;
      }),
    );
  }, [options, shapes, level, catalog, size]);
  if (!choose) return null;
  return (
    <fieldset
      className="puzzle-answer choice-answer pz-choose"
      disabled={disabled}
      data-checked={checked ? "true" : undefined}
    >
      <legend className="pz-legend">{t("play.chooseLegend")}</legend>
      <div
        className="pz-choose-grid"
        ref={grid}
        data-count={options.length}
        data-wide={layout.wide || undefined}
        style={
          {
            "--pz-ratio": layout.ratio.toFixed(2),
            "--pz-diagram": `${Math.round(layout.width)}px`,
          } as CSSProperties
        }
      >
        {options.map((item, index) => {
          const right = item === choose.correct;
          const reason = words.worked[choose.simulate[item]?.reasonKey ?? ""] ?? "";
          const title = `${id}-${index}-title`;
          const outcome = `${id}-${index}-outcome`;
          const picture = pictures.get(item) ?? "";
          return (
            <div
              key={item}
              className="pz-option"
              data-selected={option === item || undefined}
              data-outcome={checked ? (right ? "pass" : "fail") : undefined}
              data-picked={checked === item || undefined}
            >
              <input
                className="pz-option-input"
                type="radio"
                autoComplete="off"
                name={`${id}-design`}
                value={item}
                checked={option === item}
                aria-labelledby={title}
                aria-describedby={checked && reason ? outcome : undefined}
                onChange={() => change(item)}
              />
              <span
                className="pz-diagram"
                aria-hidden="true"
                // Server text widths are estimates; the browser measures real glyphs.
                suppressHydrationWarning
                // biome-ignore lint/security/noDangerouslySetInnerHtml: boardSvg escapes every label and attribute.
                dangerouslySetInnerHTML={{ __html: picture }}
              />
              <span className="pz-option-head">
                <span className="pz-radio" aria-hidden="true" />
                <span className="pz-option-title" id={title}>
                  {words.options?.[item] ?? item}
                </span>
                {checked === item && <span className="pz-tag">{t("play.choosePick")}</span>}
              </span>
              {checked && (
                <span className="pz-outcome" id={outcome}>
                  <span className="pz-outcome-head">
                    <Glyph name={right ? "pass" : "fail"} />
                    {right ? t("play.chooseRight") : t("play.chooseWrong")}
                  </span>
                  {reason && <span className="pz-outcome-text">{reason}</span>}
                </span>
              )}
            </div>
          );
        })}
      </div>
    </fieldset>
  );
}
