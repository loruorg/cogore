import type { MessageKey } from "@cogore/i18n";
import { type MouseEvent, useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import type { ApiTypes } from "../../lib/api";
import type { CoreChapter } from "../../lib/core-path";
import { type Translate, useMessages } from "../../lib/i18n";
import { localDB } from "../../state/local";
import { FigureCard } from "../figures/FigureCard";
import { chapterFigure } from "../figures/kinds";
import { figureTexts } from "../figures/texts";
import { DailyLink } from "./DailyLink";
import { Difficulty, firstSentence, LevelPopover, StarGlyph, Stars } from "./LevelPopover";
import { TypeGlyph } from "./TypeGlyph";
import { type LevelState, mapUnlocks } from "./unlock";
import { motionReduced, useCountUp } from "./useCountUp";
import "./map.css";

export interface MapLevel {
  id: string;
  title: string;
  world: string;
  order: number;
  type: string;
  difficulty: number;
  concepts: string[];
  brief: string;
  span?: string;
}
export interface MapWorld {
  id: string;
  name: string;
  focus: string;
}
type Progress = Record<string, ApiTypes["ProgressEntry"]>;

function readOpenAll() {
  try {
    return localStorage.getItem("cogore:open-all") === "1";
  } catch {
    return false;
  }
}

const check = "M6.5 12.5L10.5 16.5L17.5 8.5";
const lock = "M8.5 11V8.5C8.5 6.5 10 5.5 12 5.5S15.5 6.5 15.5 8.5V11M7 11H17V18.5H7Z";

/** A small round mark on a node corner: a check for passed, a lock for locked. */
function Badge({ state }: { state: LevelState | "passed" | "locked" }) {
  if (state !== "passed" && state !== "locked") return null;
  return (
    <span className="map-badge" data-kind={state} aria-hidden="true">
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d={state === "passed" ? check : lock} />
      </svg>
    </span>
  );
}

/**
 * A level node: a round pad (a rounded square for a boss) with the glyph of the level
 * type. The state shows as shape and glyph: filled with a check (passed), a strong ring
 * (next), a plain ring (open) or a dashed ring with a lock (locked).
 */
function Node({ type, boss, state }: { type: string; boss?: boolean; state: LevelState }) {
  return (
    <span className="map-node" data-boss={boss || undefined} aria-hidden="true">
      <svg className="map-pad" viewBox="0 0 48 48" aria-hidden="true">
        {boss ? (
          <rect className="map-pad-body" x="3" y="3" width="42" height="42" rx="13" />
        ) : (
          <circle className="map-pad-body" cx="24" cy="24" r="21.5" />
        )}
      </svg>
      <TypeGlyph type={type} className="map-node-glyph" />
      <Badge state={state} />
    </span>
  );
}

/** Done of total as a thin bar. The fill grows when progress loads. */
function Meter({ done, total }: { done: number; total: number }) {
  return (
    <span className="map-meter" aria-hidden="true">
      <span
        className="map-meter-fill"
        style={{ "--done": total ? done / total : 0 } as React.CSSProperties}
      />
    </span>
  );
}

/**
 * The levels of a folded chapter at a glance: one dot per level on phones, a small node
 * with the type glyph on wide screens. Decoration only; the count is in the text.
 */
function Glance({ levels }: { levels: Array<{ id: string; type: string; state: LevelState }> }) {
  return (
    <span className="map-glance" aria-hidden="true">
      {levels.map((level) => (
        <span key={level.id} data-s={level.state}>
          <TypeGlyph type={level.type} className="map-glance-glyph" />
        </span>
      ))}
    </span>
  );
}

/** A number that counts up when progress loads. */
function Count({ value }: { value: number }) {
  return <>{useCountUp(value)}</>;
}

interface RowProps {
  level: MapLevel;
  number: string;
  state: LevelState;
  stars: number;
  t: Translate;
  index: number;
  boss?: boolean;
  lockedBy?: string | undefined;
  /** The row a "Levels" back link points at. Each level has exactly one. */
  anchor?: boolean;
  /** A trace runs from this node to the next one. */
  segment?: boolean;
  /** One signal pulse travels along the trace into this node. */
  mark?: boolean;
  /** Open the level popover instead of the level. Without a script the row is a link. */
  onOpen?: (event: MouseEvent<HTMLAnchorElement>) => void;
  /** A search hit is a direct link, also when the level is still locked on the path. */
  link?: boolean;
  popover?: React.ReactNode;
}

/** One level: the node on the trace, the number and title, the type and the state. */
function Row({
  level,
  number,
  state,
  stars,
  t,
  index,
  boss,
  lockedBy,
  anchor,
  segment,
  mark,
  onOpen,
  popover,
  link = false,
}: RowProps) {
  const body = (
    <>
      <Node type={level.type} boss={boss} state={state} />
      <span className="map-row-text">
        <span className="map-row-line">
          <span className="map-row-number mono">{number}</span>{" "}
          <span className="map-row-title">{level.title}</span>
        </span>
        <span className="map-row-type">
          {boss && <span className="map-row-boss">{t("map.boss")}</span>}
          {t(`level.type.${level.type}` as MessageKey)}
        </span>
      </span>
      <span className="map-row-end">
        {state === "passed" ? (
          <Stars count={stars} t={t} />
        ) : state === "next" ? (
          <span className="map-row-next">{t("map.next")}</span>
        ) : state === "locked" ? (
          <span className="sr-only">{t("map.locked")}</span>
        ) : null}
      </span>
    </>
  );
  return (
    <li
      className="map-row"
      data-level={anchor ? level.id : undefined}
      data-state={state}
      data-boss={boss || undefined}
      style={{ "--i": index } as React.CSSProperties}
    >
      {segment && <span className="map-trace" aria-hidden="true" />}
      {mark && <span className="map-mark" aria-hidden="true" />}
      {state === "locked" && !link ? (
        <span
          className="map-row-body"
          title={lockedBy ? t("map.lockedBy", { title: lockedBy }) : undefined}
        >
          {body}
        </span>
      ) : (
        <a
          className="map-row-body"
          href={`/play/${level.id}`}
          aria-haspopup={onOpen ? "dialog" : undefined}
          onClick={onOpen}
        >
          {body}
        </a>
      )}
      {popover}
    </li>
  );
}

const two = (value: number) => String(value).padStart(2, "0");

/** Scroll a level row into view and mark it for a moment. Smooth unless motion is reduced. */
function reveal(target: HTMLElement) {
  for (
    let fold = target.closest("details");
    fold;
    fold = fold.parentElement?.closest("details") ?? null
  )
    fold.open = true;
  requestAnimationFrame(() => {
    const box = target.getBoundingClientRect();
    if (box.top < 88 || box.bottom > innerHeight - 24)
      target.scrollIntoView({ block: "center", behavior: motionReduced() ? "auto" : "smooth" });
    target.dataset.target = "";
    setTimeout(() => delete target.dataset.target, 2400);
  });
}

export default function LevelMap({
  levels,
  chapters,
  worlds,
  daily = false,
  codeProblems = 0,
}: {
  levels: MapLevel[];
  chapters: CoreChapter[];
  worlds: MapWorld[];
  /** True when this build has the Daily page. */
  daily?: boolean;
  /** The number of code practice problems. With none, the map shows no link to them. */
  codeProblems?: number;
}) {
  const { t, locale } = useMessages();
  const [search, setSearch] = useState("");
  const [progress, setProgress] = useState<Progress>({});
  const [openAll, setOpenAll] = useState(false);
  const [popover, setPopover] = useState<string | null>(null);
  const [keyHint, setKeyHint] = useState("");
  const root = useRef<HTMLDivElement>(null);
  const searchInput = useRef<HTMLInputElement>(null);
  const opener = useRef<HTMLElement | null>(null);
  const byId = useMemo(() => new Map(levels.map((level) => [level.id, level])), [levels]);
  useEffect(() => {
    let active = true;
    setOpenAll(readOpenAll());
    setKeyHint(/Mac|iPhone|iPad/.test(navigator.platform) ? "⌘K" : "Ctrl K");
    // Words typed before the script ran stay in the field. Use them.
    const typed = searchInput.current?.value ?? "";
    if (typed) setSearch(typed);
    const load = () =>
      void localDB()
        .then((db) => db.getAll("progress"))
        .then((entries) => {
          if (active)
            setProgress(Object.fromEntries(entries.map((entry) => [entry.levelRef, entry])));
        })
        .catch(() => {});
    load();
    // A back link from a level (`/map#signal-03`) opens that level's chapter or world and
    // scrolls to it when it is out of view, so the Continue card stays in sight.
    const toHash = () => {
      const wanted = decodeURIComponent(location.hash.slice(1));
      const target = wanted
        ? document.querySelector<HTMLElement>(`[data-level="${CSS.escape(wanted)}"]`)
        : null;
      if (target) reveal(target);
    };
    toHash();
    addEventListener("hashchange", toHash);
    document.addEventListener("cogore:progress", load);
    const key = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        searchInput.current?.focus();
      }
    };
    document.addEventListener("keydown", key);
    return () => {
      active = false;
      removeEventListener("hashchange", toHash);
      document.removeEventListener("cogore:progress", load);
      document.removeEventListener("keydown", key);
    };
  }, []);
  // A tap outside the open popover closes it. Focus stays where the player put it.
  useEffect(() => {
    if (!popover) return;
    const outside = (event: PointerEvent) => {
      const target = event.target;
      if (!(target instanceof Element)) return;
      if (target.closest(".map-pop") || target.closest(".map-row-body") === opener.current) return;
      setPopover(null);
    };
    const onEscape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      setPopover(null);
      opener.current?.focus();
    };
    document.addEventListener("pointerdown", outside);
    document.addEventListener("keydown", onEscape);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("keydown", onEscape);
    };
  }, [popover]);

  const passed = (id: string) => Boolean(progress[id]?.firstPassAt);
  const stars = (id: string) => (passed(id) ? (progress[id]?.stars ?? 0) : 0);
  const unlocks = mapUnlocks(chapters, passed, openAll);
  const { core, next, current } = unlocks;
  const coreSet = new Set(core);

  // The pulse on the trace and the ring on the next node loop only while the next node is
  // on screen and the tab is visible.
  useEffect(() => {
    const map = root.current;
    const node = map?.querySelector('.map-row[data-state="next"]');
    if (!map || !node) return;
    let seen = true;
    const sync = () => {
      if (seen && !document.hidden) delete map.dataset.idle;
      else map.dataset.idle = "";
    };
    const watch = new IntersectionObserver((entries) => {
      seen = entries.some((entry) => entry.isIntersecting);
      sync();
    });
    watch.observe(node);
    document.addEventListener("visibilitychange", sync);
    return () => {
      watch.disconnect();
      document.removeEventListener("visibilitychange", sync);
    };
  });

  const position = (id: string) => two(core.indexOf(id) + 1);
  const lockedBy = (id: string) => {
    const index = core.indexOf(id);
    return index > 0 ? byId.get(core[index - 1] ?? "")?.title : undefined;
  };
  const nextLevel = next ? byId.get(next) : undefined;
  const passedCount = levels.filter((level) => passed(level.id)).length;
  const coreDone = core.filter(passed).length;
  const coreStars = core.reduce((sum, id) => sum + stars(id), 0);
  const depthLevels = levels.filter((level) => !coreSet.has(level.id));
  const depthDone = depthLevels.filter((level) => passed(level.id)).length;
  const query = search.trim().toLowerCase();
  const found = query
    ? levels.filter((level) =>
        `${level.title} ${level.world} ${level.concepts.join(" ")} ${level.type} ${t(`level.type.${level.type}` as MessageKey)}`
          .toLowerCase()
          .includes(query),
      )
    : [];
  const onOpen = (id: string) => (event: MouseEvent<HTMLAnchorElement>) => {
    // A new tab or window keeps the plain link.
    if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey)
      return;
    event.preventDefault();
    opener.current = event.currentTarget;
    setPopover((value) => (value === id ? null : id));
  };
  const closePopover = (returnFocus: boolean) => {
    setPopover(null);
    if (returnFocus) opener.current?.focus();
  };
  const popoverFor = (level: MapLevel, number: string, state: LevelState, boss: boolean) =>
    popover === level.id ? (
      <LevelPopover
        level={level}
        number={number}
        state={state}
        boss={boss}
        entry={progress[level.id]}
        lockedBy={lockedBy(level.id)}
        t={t}
        close={closePopover}
      />
    ) : null;
  const toggleOpenAll = () => {
    const value = !openAll;
    setOpenAll(value);
    try {
      localStorage.setItem("cogore:open-all", value ? "1" : "0");
    } catch {
      // Without storage the choice lasts for this visit only.
    }
  };
  const worldRows = (world: MapWorld) =>
    levels
      .filter((level) => level.world === world.id && !coreSet.has(level.id))
      .sort((a, b) => a.order - b.order);
  const worldName = (world: MapWorld) => t(`map.world.${world.id}` as MessageKey);
  const worldFocus = (world: MapWorld) => t(`map.focus.${world.id}` as MessageKey);

  /** A depth world: a card that folds open to its own list of levels. */
  const worldCard = (world: MapWorld) => {
    const rows = worldRows(world);
    const open = unlocks.worldOpen(world.id);
    const done = rows.filter((level) => passed(level.id)).length;
    return (
      <li
        key={world.id}
        id={world.id}
        className="map-world"
        hidden={!open}
        data-state={open ? "open" : "locked"}
      >
        <details className="map-fold">
          <summary className="map-head map-world-head">
            <span className="map-world-pad mono" aria-hidden="true">
              {worldName(world).slice(0, 2)}
            </span>
            <span className="map-head-text">
              <span className="map-head-title">{worldName(world)}</span>
              <span className="map-head-blurb">{worldFocus(world)}</span>
              <Meter done={done} total={rows.length} />
            </span>
            <span className="map-head-meta tabular">
              {t("map.count", { done, total: rows.length })}
            </span>
          </summary>
          <ol className="map-rows map-list">
            {rows.map((level, row) => {
              const state = unlocks.state(level.id, level.world);
              const number = two(level.order);
              return (
                <Row
                  key={level.id}
                  level={level}
                  number={number}
                  state={state}
                  stars={stars(level.id)}
                  index={row}
                  anchor
                  segment={row < rows.length - 1}
                  t={t}
                  onOpen={open ? onOpen(level.id) : undefined}
                  popover={popoverFor(level, number, state, false)}
                />
              );
            })}
          </ol>
        </details>
      </li>
    );
  };
  /** A world that is not open yet: its name, its focus and the chapter that opens it. */
  const lockedCard = (world: MapWorld) =>
    unlocks.worldOpen(world.id) ? null : (
      <li key={`${world.id}-locked`} className="map-world-locked">
        <span className="map-world-pad mono" aria-hidden="true">
          {worldName(world).slice(0, 2)}
        </span>
        <span className="map-head-text">
          <span className="map-head-title">
            {worldName(world)}
            <span className="sr-only"> · {t("map.locked")}</span>
          </span>
          <span className="map-head-blurb">{worldFocus(world)}</span>
        </span>
      </li>
    );
  const shownWorld = (id: string) =>
    worlds.find((world) => world.id === id && worldRows(world).length > 0);
  /** Depth worlds in groups: the chapter that opens them, then worlds no chapter names. */
  const groups = chapters
    .map((chapter, index) => ({
      key: chapter.id,
      title: `${t("map.chapter", { number: index + 1 })} · ${chapter.title}`,
      chapter: index,
      worlds: chapter.opensWorlds
        .map(shownWorld)
        .filter((world): world is MapWorld => Boolean(world)),
    }))
    .filter((group) => group.worlds.length > 0);
  const loose = worlds.filter(
    (world) => unlocks.opensIn(world.id) < 0 && worldRows(world).length > 0,
  );
  const currentChapter = current >= 0 ? chapters[current] : undefined;
  const placeInChapter = currentChapter && next ? currentChapter.levels.indexOf(next) : -1;

  return (
    <div className="map" ref={root} data-popover={popover ? "open" : undefined}>
      <div className="map-top">
        <h1 className="page-title">{t("map.title")}</h1>
        {daily && <DailyLink t={t} />}
        <p className="page-lead map-lead">
          {passedCount === 0
            ? t("map.leadNew")
            : t("map.leadProgress", { passed: passedCount, total: levels.length })}
        </p>
        <div className="map-search">
          <label className="map-search-field">
            <span className="sr-only">{t("map.search")}</span>
            <Icon name="inspect" />
            <input
              ref={searchInput}
              type="search"
              placeholder={t("map.search")}
              autoCapitalize="none"
              autoCorrect="off"
              spellCheck={false}
              enterKeyHint="search"
              value={search}
              onChange={(event) => setSearch(event.target.value)}
            />
          </label>
          {keyHint && !search && (
            <span className="map-search-key" aria-hidden="true">
              {keyHint}
            </span>
          )}
        </div>
      </div>

      {query ? (
        <section className="map-results" aria-label={t("map.results")}>
          {found.length ? (
            <ol className="map-rows map-list">
              {found.map((level, index) => (
                <Row
                  key={level.id}
                  level={level}
                  number={coreSet.has(level.id) ? position(level.id) : two(level.order)}
                  state={unlocks.state(level.id, level.world)}
                  stars={stars(level.id)}
                  index={index}
                  lockedBy={lockedBy(level.id)}
                  t={t}
                  link
                />
              ))}
            </ol>
          ) : (
            <p className="map-empty">{t("map.noResults", { query: search.trim() })}</p>
          )}
        </section>
      ) : (
        <>
          {nextLevel ? (
            <section className="map-continue" aria-labelledby="map-continue-title">
              <h2 id="map-continue-title">{nextLevel.title}</h2>
              <p className="map-continue-where">
                {t(passedCount === 0 ? "map.start" : "map.continue", {
                  chapter: current + 1,
                  title: chapters[current]?.title ?? "",
                })}
              </p>
              <p className="map-continue-brief">
                {nextLevel.id === "signal-01"
                  ? t("play.fix.cache")
                  : firstSentence(nextLevel.brief)}
              </p>
              <p className="map-continue-chips">
                {coreSet.has(nextLevel.id) && (
                  <span className="map-chip mono">
                    {position(nextLevel.id)} / {two(core.length)}
                  </span>
                )}
                <span className="map-chip">
                  <TypeGlyph type={nextLevel.type} className="map-chip-glyph" />
                  {t(`level.type.${nextLevel.type}` as MessageKey)}
                </span>
                <span className="map-chip map-chip-soft">
                  {t("challenge.difficulty")}
                  <Difficulty value={nextLevel.difficulty} t={t} />
                </span>
              </p>
              {currentChapter && placeInChapter >= 0 && (
                <div className="map-strip">
                  <ol aria-hidden="true">
                    {currentChapter.levels.map((id) => {
                      const level = byId.get(id);
                      return level ? (
                        <li key={id} data-s={unlocks.state(id, level.world)}>
                          <TypeGlyph type={level.type} className="map-strip-glyph" />
                        </li>
                      ) : null;
                    })}
                  </ol>
                  <span className="map-strip-text">
                    {t("map.levelOf", {
                      number: placeInChapter + 1,
                      total: currentChapter.levels.length,
                    })}
                  </span>
                </div>
              )}
              <a className="btn btn-primary map-continue-play" href={`/play/${nextLevel.id}`}>
                {t("map.play")}
                <Icon name="forward" />
              </a>
            </section>
          ) : (
            <section className="map-continue" data-done="true" aria-labelledby="map-continue-title">
              <h2 id="map-continue-title">{t("map.doneTitle")}</h2>
              <p className="map-continue-brief">{t("map.doneText")}</p>
            </section>
          )}

          <dl className="map-stats">
            <div>
              <dt>{t("map.core")}</dt>
              <dd className="mono">
                <Count value={coreDone} />
                <span>/{core.length}</span>
              </dd>
              <Meter done={coreDone} total={core.length} />
            </div>
            <div>
              <dt>{t("map.statStars")}</dt>
              <dd className="mono">
                <Count value={coreStars} />
                <span>/{core.length * 3}</span>
              </dd>
              <Meter done={coreStars} total={core.length * 3} />
            </div>
            {depthLevels.length > 0 && (
              <div>
                <dt>{t("map.depth")}</dt>
                <dd className="mono">
                  <Count value={depthDone} />
                  <span>/{depthLevels.length}</span>
                </dd>
                <Meter done={depthDone} total={depthLevels.length} />
              </div>
            )}
          </dl>

          <section className="map-board" id="core" aria-labelledby="map-core-title">
            <div className="map-section-head">
              <h2 id="map-core-title">{t("map.core")}</h2>
              {nextLevel && (
                <button
                  className="btn btn-text map-open-all"
                  type="button"
                  aria-pressed={openAll}
                  onClick={toggleOpenAll}
                >
                  {openAll ? t("map.lockAgain") : t("map.openAll")}
                </button>
              )}
            </div>
            <ol className="map-path">
              {chapters.map((chapter, index) => {
                const done = chapter.levels.filter(passed).length;
                const reached = unlocks.chapterOpen(index);
                const state =
                  done === chapter.levels.length ? "passed" : reached ? "open" : "locked";
                const chapterStars = chapter.levels.reduce((sum, id) => sum + stars(id), 0);
                const opens = chapter.opensWorlds
                  .map(shownWorld)
                  .filter((world): world is MapWorld => Boolean(world));
                const figure = chapterFigure(chapter.id);
                return (
                  <li key={chapter.id} className="map-chapter" data-state={state}>
                    <span className="map-trace" aria-hidden="true" />
                    <details className="map-fold" open={index === current}>
                      <summary className="map-head">
                        <span className="map-chapter-pad mono" aria-hidden="true">
                          {two(index + 1)}
                          <Badge state={state} />
                        </span>
                        <span className="map-head-text">
                          <span className="map-head-title">
                            <span className="sr-only">
                              {t("map.chapter", { number: index + 1 })}:{" "}
                            </span>
                            {chapter.title}
                          </span>
                          <span className="map-head-blurb">{chapter.blurb}</span>
                          <Glance
                            levels={chapter.levels.map((id) => ({
                              id,
                              type: byId.get(id)?.type ?? "build",
                              state: unlocks.state(id, byId.get(id)?.world ?? ""),
                            }))}
                          />
                        </span>
                        <span className="map-head-meta tabular">
                          {reached ? (
                            <>
                              <span>{t("map.count", { done, total: chapter.levels.length })}</span>
                              {chapterStars > 0 && (
                                <span
                                  className="map-head-stars"
                                  title={t("map.starsOf", {
                                    done: chapterStars,
                                    total: chapter.levels.length * 3,
                                  })}
                                >
                                  <StarGlyph />
                                  {chapterStars}
                                </span>
                              )}
                            </>
                          ) : (
                            <>
                              <Icon name="lock" />
                              {t("map.locked")}
                            </>
                          )}
                        </span>
                      </summary>
                      <ol className="map-rows map-track">
                        {chapter.levels.map((id, place) => {
                          const level = byId.get(id);
                          if (!level) return null;
                          const levelState = unlocks.state(id, level.world);
                          const boss = id === chapter.boss;
                          const number = position(id);
                          return (
                            <Row
                              key={id}
                              level={level}
                              number={number}
                              state={levelState}
                              stars={stars(id)}
                              index={place}
                              boss={boss}
                              anchor
                              segment={place < chapter.levels.length - 1}
                              mark={id === next}
                              lockedBy={lockedBy(id)}
                              t={t}
                              onOpen={onOpen(id)}
                              popover={popoverFor(level, number, levelState, boss)}
                            />
                          );
                        })}
                      </ol>
                      {(opens.length > 0 || figure) && (
                        <div className="map-foot">
                          {opens.length > 0 && (
                            <p className="map-opens">
                              <span className="map-opens-label">{t("map.opensLabel")}</span>
                              {opens.map((world) =>
                                unlocks.worldOpen(world.id) ? (
                                  <a
                                    key={world.id}
                                    className="map-opens-world"
                                    href={`#${world.id}`}
                                  >
                                    <span className="map-opens-name">{worldName(world)}</span>
                                    <span className="map-opens-count mono">
                                      {worldRows(world).filter((level) => passed(level.id)).length}/
                                      {worldRows(world).length}
                                    </span>
                                    <span className="map-opens-focus">{worldFocus(world)}</span>
                                    <Icon name="forward" />
                                  </a>
                                ) : (
                                  <span key={world.id} className="map-opens-world" data-locked="">
                                    <Icon name="lock" />
                                    <span className="map-opens-name">{worldName(world)}</span>
                                    <span className="map-opens-focus">{worldFocus(world)}</span>
                                  </span>
                                ),
                              )}
                            </p>
                          )}
                          {figure && (
                            <FigureCard
                              kind={figure}
                              texts={figureTexts(figure, t)}
                              locale={locale}
                              className="map-figure"
                              eager={index === 0}
                            />
                          )}
                        </div>
                      )}
                    </details>
                  </li>
                );
              })}
              <li className="map-end" data-state={next ? "locked" : "passed"}>
                <span className="map-end-pad" aria-hidden="true">
                  <svg viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M7 20V4M7 5H17L14.5 8.5L17 12H7" />
                  </svg>
                </span>
                <p>{t("map.end")}</p>
              </li>
            </ol>
          </section>

          {(groups.length > 0 || loose.length > 0) && (
            <section className="map-depth" id="depth" aria-labelledby="map-depth-title">
              <div className="map-section-head">
                <h2 id="map-depth-title">{t("map.depth")}</h2>
                <span className="map-section-count mono">
                  <Count value={depthDone} />/{depthLevels.length}
                </span>
              </div>
              <p className="map-depth-lead">{t("map.depthLead")}</p>
              {groups.map((group) => {
                const locked = !unlocks.chapterOpen(group.chapter);
                return (
                  <div
                    key={group.key}
                    className="map-group"
                    data-state={locked ? "locked" : "open"}
                  >
                    <h3 className="map-group-title">
                      {group.title}
                      {locked && (
                        <span className="map-group-lock">
                          <Icon name="lock" />
                          {t("map.locked")}
                        </span>
                      )}
                    </h3>
                    <ul
                      className="map-worlds"
                      aria-label={t("map.worldsOf", { title: group.title })}
                    >
                      {group.worlds.map((world) => [worldCard(world), lockedCard(world)])}
                    </ul>
                  </div>
                );
              })}
              {loose.length > 0 && (
                <div className="map-group map-loose">
                  <h3 className="map-group-title">{t("map.moreWorlds")}</h3>
                  <ul className="map-worlds">{loose.map(worldCard)}</ul>
                </div>
              )}
            </section>
          )}

          {codeProblems > 0 && (
            <section className="map-code" aria-labelledby="map-code-title">
              <div className="map-section-head">
                <h2 id="map-code-title">{t("map.code")}</h2>
                <span className="map-section-count mono">{codeProblems}</span>
              </div>
              <p className="map-depth-lead">{t("map.codeLead")}</p>
              <a className="btn btn-secondary" href="/code">
                {t("map.codeOpen")}
                <Icon name="forward" />
              </a>
            </section>
          )}
        </>
      )}
    </div>
  );
}
