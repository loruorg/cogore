import { BoardModel, boardSvg, createDocument } from "@cogore/board";
import { type MessageKey, message } from "@cogore/i18n";
import type {
  BoardPair,
  BoardRun,
  BoardSnapshot,
  ComparisonSpec,
  ComparisonText,
  ConceptSpec,
  ConceptText,
  PartSpec,
  RunTarget,
  Target,
  Traffic,
} from "@cogore/schema";
import { readContent } from "../../lib/content";
import { className, metricName, metricValue, targetText } from "../../lib/metrics";
import { conceptRef } from "../figures/concepts";
import type { FigureRef } from "../figures/texts";
import { portraitBoard } from "../play/portrait";
import { readLevelPages, type Where } from "./level-data";

/** A level link on a concept or comparison page. */
export interface LevelLink {
  id: string;
  title: string;
  type: string;
  where: Where;
  href: string;
}

/** A page link with its title. */
export interface PageLink {
  id: string;
  title: string;
  href: string;
}

/** One row of a result table: the goal, then the value and the verdict of each board. */
export interface ResultRow {
  key: string;
  label: string;
  goal: string;
  a: { value: string; pass: boolean | null };
  b: { value: string; pass: boolean | null };
}

/** The two board pictures and the result table of one measured pair. */
export interface PairView {
  a: string;
  b: string;
  passA: boolean;
  passB: boolean;
  rows: ResultRow[];
}

export interface LearnPageData {
  spec: ConceptSpec;
  text: ConceptText;
  parent: PageLink | null;
  children: PageLink[];
  numbers: { key: string; label: string; value: string }[];
  board: PairView | null;
  levels: LevelLink[];
  related: PageLink[];
  comparisons: PageLink[];
  figure: FigureRef | null;
}

export interface VsCaseView extends PairView {
  id: string;
  text: string;
}

export interface VsPageData {
  spec: ComparisonSpec;
  text: ComparisonText;
  cases: VsCaseView[];
  concepts: PageLink[];
  levels: LevelLink[];
}

/** Build only. A board as static SVG: one wide picture and one tall picture for phones. */
export function boardPicture(board: BoardSnapshot, parts: ReadonlyMap<string, PartSpec>): string {
  const draw = (snapshot: BoardSnapshot, width: number, height: number) => {
    const doc = createDocument(snapshot);
    const model = new BoardModel(doc, parts);
    try {
      return boardSvg(model, width, height, { padding: 32 }).svg;
    } finally {
      model.destroy();
      doc.destroy();
    }
  };
  return `<div class="play-static-landscape">${draw(board, 960, 600)}</div><div class="play-static-portrait">${draw(portraitBoard(board), 390, 560)}</div>`;
}

const pass = (value: boolean | undefined) => value ?? null;

/**
 * The rows of a result table: each target with its goal, then the monthly cost, and p99
 * and the error rate when no target names them.
 */
export function resultRows(
  pair: BoardPair,
  targets: readonly Target[],
  traffic: Traffic,
): ResultRow[] {
  const classes = traffic.classes.length;
  const rows: ResultRow[] = [];
  const find = (run: BoardRun, index: number): RunTarget | undefined => run.targets[index];
  targets.forEach((target, index) => {
    const a = find(pair.a, index);
    const b = find(pair.b, index);
    const name = metricName(target.metric);
    rows.push({
      key: `${target.metric}:${target.class ?? ""}:${index}`,
      label: classes > 1 && target.class ? `${name} (${className(target.class)})` : name,
      goal: targetText(target),
      a: { value: a ? metricValue(target.metric, a.measured) : "", pass: pass(a?.pass) },
      b: { value: b ? metricValue(target.metric, b.measured) : "", pass: pass(b?.pass) },
    });
  });
  const named = new Set(
    targets
      .filter((target) => !target.class || target.class === traffic.primaryClass)
      .map((target) => target.metric),
  );
  const extra: [string, (run: BoardRun) => number][] = [["cost", (run) => run.costUsdMonth]];
  // Batch and lab boards report no request latency: a p99 of 0 on both says nothing.
  if (!named.has("p99") && (pair.a.p99Ms > 0 || pair.b.p99Ms > 0))
    extra.push(["p99", (run) => run.p99Ms]);
  if (!named.has("errorRate")) extra.push(["errorRate", (run) => run.errorRate]);
  for (const [metric, value] of extra)
    rows.push({
      key: metric,
      label: metricName(metric),
      goal: "",
      a: { value: metricValue(metric, value(pair.a)), pass: null },
      b: { value: metricValue(metric, value(pair.b)), pass: null },
    });
  // A broken level rule (host capacity, budget) fails a board even when its targets pass.
  const broken = (run: BoardRun) => run.failedLimits ?? [];
  if (broken(pair.a).length || broken(pair.b).length) {
    const cell = (run: BoardRun) => ({
      value: broken(run)
        .map((kind) => message(`report.limit.${kind}` as MessageKey))
        .join(", "),
      pass: broken(run).length === 0,
    });
    rows.push({
      key: "limits",
      label: message("learn.rules"),
      goal: message("learn.rulesGoal"),
      a: cell(pair.a),
      b: cell(pair.b),
    });
  }
  return rows;
}

function pairView(
  pair: BoardPair,
  targets: readonly Target[],
  traffic: Traffic,
  catalog: ReadonlyMap<string, PartSpec>,
): PairView {
  return {
    a: boardPicture(pair.a.board, catalog),
    b: boardPicture(pair.b.board, catalog),
    passA: pair.a.pass,
    passB: pair.b.pass,
    rows: resultRows(pair, targets, traffic),
  };
}

/** "0.1 ms", "100,000 ops/s", "4 USD/mo", "50%". */
export function numberText(value: number, unit: string): string {
  const text = value.toLocaleString("en", { maximumFractionDigits: 3 });
  return unit === "%" ? `${text}%` : `${text} ${unit}`;
}

let titles: Map<string, string> | undefined;

/** Build only. The title of each concept page in the pack, by concept ID. */
export function conceptTitles(): ReadonlyMap<string, string> {
  if (titles) return titles;
  const { core, text } = readContent();
  titles = new Map(
    Object.keys(core.concepts).flatMap((id) => {
      const words = text.concepts[id];
      return words ? [[id, words.title] as const] : [];
    }),
  );
  return titles;
}

let cache: { learn: LearnPageData[]; vs: VsPageData[] } | undefined;

/** Build only. Every concept and comparison page of the pack, with its page data. */
export function readReadPages(): { learn: LearnPageData[]; vs: VsPageData[] } {
  if (cache) return cache;
  const { core, text } = readContent();
  const catalog = new Map(Object.entries(core.catalog.parts));
  const levels = new Map(
    readLevelPages().map((page) => [
      page.level.spec.id,
      {
        id: page.level.spec.id,
        title: page.words.title,
        type: page.level.spec.type,
        where: page.where,
        href: `/l/${page.level.spec.id}`,
      } satisfies LevelLink,
    ]),
  );
  const levelLinks = (ids: readonly string[]) =>
    ids.flatMap((id) => {
      const link = levels.get(id);
      return link ? [link] : [];
    });
  const conceptText = (id: string) => {
    const words = text.concepts[id];
    if (!words) throw new Error(`Concept text is missing: ${id}`);
    return words;
  };
  const conceptLink = (id: string): PageLink[] =>
    core.concepts[id] ? [{ id, title: conceptText(id).title, href: `/learn/${id}` }] : [];
  const comparisonLink = (id: string): PageLink[] => {
    const words = text.comparisons[id];
    return core.comparisons[id] && words ? [{ id, title: words.title, href: `/vs/${id}` }] : [];
  };
  const specs = Object.values(core.concepts).sort((a, b) => a.id.localeCompare(b.id));
  const learn = specs.map((spec): LearnPageData => {
    const words = conceptText(spec.id);
    const board = spec.miniBoard.spec;
    return {
      spec,
      text: words,
      parent: spec.parent ? (conceptLink(spec.parent)[0] ?? null) : null,
      children: specs
        .filter((other) => other.parent === spec.id)
        .flatMap((other) => conceptLink(other.id)),
      numbers: spec.numbers.map((number) => ({
        key: number.label,
        label: words.labels?.[number.label] ?? number.label,
        value: numberText(number.value, number.unit),
      })),
      board: spec.measured ? pairView(spec.measured, board.targets, board.traffic, catalog) : null,
      levels: levelLinks(spec.levels),
      related: spec.related.flatMap(conceptLink),
      comparisons: spec.comparisons.flatMap(comparisonLink),
      figure: conceptRef(spec.id, spec.parent),
    };
  });
  const vs = Object.values(core.comparisons)
    .sort((a, b) => a.id.localeCompare(b.id))
    .flatMap((spec): VsPageData[] => {
      const words = text.comparisons[spec.id];
      if (!words) throw new Error(`Comparison text is missing: ${spec.id}`);
      return [
        {
          spec,
          text: words,
          cases: spec.cases.flatMap((entry) =>
            entry.measured
              ? [
                  {
                    id: entry.id,
                    text: words.cases[entry.id] ?? "",
                    ...pairView(entry.measured, entry.targets, entry.traffic, catalog),
                  },
                ]
              : [],
          ),
          concepts: spec.concepts.flatMap(conceptLink),
          levels: levelLinks(spec.levels),
        },
      ];
    });
  cache = { learn, vs };
  return cache;
}
