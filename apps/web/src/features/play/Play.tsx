import {
  BoardModel,
  createDocument,
  exportDocument,
  isEditableTarget,
  openLocalBoard,
  roots,
  simulationSnapshot,
  type TrafficSource,
} from "@cogore/board";
import type {
  BoardCheckpoint,
  BoardSnapshot,
  BuiltLevel,
  LevelText,
  PartGauge,
  PartSpec,
  PathSelection,
  PlayerAnswer,
  PriceTable,
  TestReport,
} from "@cogore/schema";
import {
  createSimulator,
  type RunOptions,
  type SimOutputSummary,
  type SimulatorClient,
} from "@cogore/sim";
import {
  lazy,
  type ReactNode,
  Suspense,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { Icon } from "../../components/Icon";
import { Sheet } from "../../components/Sheet";
import type { ApiTypes } from "../../lib/api";
import { accountsEnabled } from "../../lib/features";
import { feedback } from "../../lib/feedback";
import { useMessages } from "../../lib/i18n";
import { clock, metricValue } from "../../lib/metrics";
import { worldName } from "../../lib/worlds";
import { keepGuestRun, localDB, recordProgress } from "../../state/local";
import { loadPlayer } from "../../state/player";
import { getPlayer } from "../../state/player-store";
import { type BoardApi, BoardControls } from "../board/Board";
import { boardLabels } from "../board/labels";
import { AnswerStage } from "./AnswerStage";
import { Coach } from "./Coach";
import { coachRequest } from "./CoachHint";
import { frameMetrics } from "./frames";
import { Inspector } from "./Inspector";
import { tuneKnobs } from "./Knob";
import { nextSpeed, stepSpeed, useWide } from "./layout";
import { levelSettings } from "./level-settings";
import { homeLive } from "./live";
import { Brief, MissionCard } from "./Mission";
import { PathBuild } from "./PathBuild";
import {
  initialPathSelection,
  mirroredBoard,
  PathControls,
  type PathPolicy,
  pathControlBoard,
  selectionFromBoard,
  validPathSelection,
} from "./PathControls";
import { type MenuItem, PlayMenu } from "./PlayMenu";
import { PlaySound } from "./PlaySound";
import { initialAnswer } from "./PuzzleAnswer";
import { partGlyph } from "./part-glyphs";
import { applyBoard, editCount, pathPartDetail } from "./path-build";
import { portraitBoard, portraitQuery } from "./portrait";
import { type PersonalBest, personalBest, Report, resultLine } from "./Report";
import { listenToRun, runFeedback } from "./run-feedback";
import { PlayShell, PlayTitle } from "./Shell";
import { coachCause, hasSituation, Situation } from "./Situation";
import { authoredShareDraft } from "./share-draft";
import { trayCost } from "./situation-data";
import { beginPlayUpload } from "./submit-upload";
import { Tray } from "./Tray";
import { finishTutorial, tutorialDone, tutorials } from "./tutorials";
import { usePlayKeys } from "./usePlayKeys";
import { usePlayReward } from "./usePlayReward";
import { ZoomReadout } from "./ZoomReadout";
import "./play.css";
import { partTitle } from "../../lib/part-text";

const ShareSheet = lazy(() => import("../share/ShareSheet"));

interface Props {
  level: BuiltLevel;
  words: LevelText;
  prices: PriceTable;
  catalog: PartSpec[];
  testedSettings?: Record<string, string[]>;
  suggestedParts?: string[];
  next: string | null;
  pathPolicy?: PathPolicy;
  /** Where the level sits, as the levels page shows it. */
  where?: string;
  /** The short place for the top bar: "1 / 41". */
  position?: string;
  daily?: { n: number; back: () => void; onResult: (report: TestReport) => void };
  /** The static board picture from the build. It shows until the live board is ready. */
  children?: ReactNode;
}
type Runtime = { model: BoardModel; sim: SimulatorClient; save: () => Promise<void> };

export default function Play(props: Props) {
  const { t } = useMessages();
  const startFailed = useRef("");
  startFailed.current = t("play.startFailed");
  const [runtime, setRuntime] = useState<Runtime | null>(null);
  const [error, setError] = useState("");
  // Answer puzzles and path levels grade the fixed board as given, so only build
  // levels turn on phones.
  const portrait =
    !props.daily &&
    props.level.spec.lab?.kind !== "path" &&
    !initialAnswer(props.level) &&
    typeof matchMedia === "function" &&
    matchMedia(portraitQuery).matches;
  const given = useMemo(
    () => (portrait ? portraitBoard(props.level.spec.given) : props.level.spec.given),
    [portrait, props.level.spec.given],
  );
  const boardKey =
    (props.daily ? `daily:${props.daily.n}` : `level:${props.level.spec.id}`) +
    (portrait ? ":portrait" : "");
  useEffect(() => {
    void loadPlayer();
    let cancelled = false,
      dispose: (() => void) | undefined;
    void openLocalBoard(boardKey, given, {
      title: props.words.title,
      levelId: props.level.spec.id,
      seed: props.level.spec.seed,
    })
      .then(async (local) => {
        if (cancelled) {
          await local.destroy();
          return;
        }
        const model = new BoardModel(
          local.doc,
          new Map(props.catalog.map((part) => [part.id, part])),
          props.level.spec,
          feedback,
        );
        const sim = createSimulator();
        dispose = () => {
          sim.dispose();
          model.destroy();
          void local.destroy();
        };
        await sim.api.load(props.level.spec, props.prices, props.level.spec.given.catalogVersion);
        if (cancelled) {
          dispose();
          return;
        }
        setRuntime({ model, sim, save: local.save });
      })
      .catch(() => {
        dispose?.();
        if (!cancelled) setError(startFailed.current);
      });
    return () => {
      cancelled = true;
      dispose?.();
    };
  }, [props.level, props.catalog, props.prices, props.words.title, boardKey, given]);
  if (runtime) return <PlaySession {...props} {...runtime} given={given} />;
  return (
    <PlayShell
      level={props.level}
      words={props.words}
      where={props.where ?? defaultWhere(props.level)}
      position={props.position}
      catalog={props.catalog}
      prices={props.prices}
      error={error}
      suggestedParts={props.suggestedParts}
    >
      {props.children}
    </PlayShell>
  );
}

const defaultWhere = (level: BuiltLevel) =>
  `${worldName(level.spec.world)} ${String(level.spec.order).padStart(2, "0")}`;

function readAnswer(model: BoardModel, level: BuiltLevel) {
  const saved = roots(model.doc).meta.get("answer") as PlayerAnswer | undefined;
  const fallback = initialAnswer(level);
  if (!saved || saved.type !== fallback?.type) return fallback;
  if (
    saved.type === "estimate" &&
    (saved.unit !== level.spec.estimate?.unit || !Number.isFinite(saved.value))
  )
    return fallback;
  if (saved.type === "choose" && !level.spec.choose?.options.includes(saved.option))
    return fallback;
  if (
    saved.type === "order" &&
    (!Array.isArray(saved.steps) ||
      saved.steps.length !== level.spec.orderPuzzle?.steps.length ||
      new Set(saved.steps).size !== saved.steps.length ||
      saved.steps.some((step) => !level.spec.orderPuzzle?.steps.includes(step)))
  )
    return fallback;
  return saved;
}

/** Re-render when the undo history or the edit lock changes. */
function useHistory(model: BoardModel) {
  const subscribe = useCallback(
    (notify: () => void) => {
      const a = model.historyRevision.subscribe(notify),
        b = model.editingEnabled.subscribe(notify),
        c = model.readOnly.subscribe(notify);
      return () => {
        a();
        b();
        c();
      };
    },
    [model],
  );
  const snapshot = () =>
    `${model.undoManager.canUndo()}:${model.undoManager.canRedo()}:${model.editingEnabled.peek() && !model.readOnly.peek()}`;
  const [undo, redo, editable] = useSyncExternalStore(subscribe, snapshot, snapshot)
    .split(":")
    .map((value) => value === "true");
  return { canUndo: Boolean(undo && editable), canRedo: Boolean(redo && editable) };
}

/** The simulation snapshot of the board, new after each board change. */
function useBoardSnapshot(model: BoardModel, on: boolean): BoardSnapshot | null {
  const cache = useRef<{ revision: number; board: BoardSnapshot } | null>(null);
  const subscribe = useCallback(
    (notify: () => void) => (on ? model.scene.revision.subscribe(() => notify()) : () => {}),
    [model, on],
  );
  const read = () => {
    if (!on) return null;
    const revision = model.scene.revision.peek();
    if (cache.current?.revision !== revision)
      cache.current = { revision, board: simulationSnapshot(model.doc) };
    return cache.current.board;
  };
  return useSyncExternalStore(subscribe, read, read);
}

/** True when the board holds a part that the player added from the allowed list. */
function useAddedPart(model: BoardModel, level: BuiltLevel, on: boolean): boolean {
  const subscribe = useCallback(
    (notify: () => void) => (on ? model.scene.revision.subscribe(() => notify()) : () => {}),
    [model, on],
  );
  const read = () => {
    if (!on) return false;
    const given = new Set(level.spec.given.parts.map((part) => part.id));
    const allowed = level.spec.limits.allowedParts;
    return [...model.scene.nodes.values()].some(
      (node) => allowed.includes(node.type) && !given.has(node.id),
    );
  };
  return useSyncExternalStore(subscribe, read, read);
}

function PlaySession({
  model,
  sim,
  save,
  level,
  words,
  next,
  daily,
  pathPolicy,
  given,
  where,
  position,
  catalog,
  testedSettings,
  suggestedParts,
  prices,
}: Props & Runtime & { given: BoardSnapshot }) {
  const { t, locale } = useMessages();
  // Path parts take their names (light-10: "London") and their second line (a role or a
  // setting) from the level text.
  const labels = useMemo(() => {
    const base = boardLabels(t, locale);
    if (level.spec.lab?.kind !== "path") return base;
    const names = words.options ?? {};
    return {
      ...base,
      partTitle: (type: string, id?: string) =>
        (id && Object.hasOwn(names, id) ? names[id] : undefined) || base.partTitle(type, id),
      partDetail: (_type: string, id: string) =>
        pathPartDetail(model.scene.nodes.get(id)?.props ?? {}, names),
    };
  }, [t, locale, level.spec.lab?.kind, words.options, model]);
  const pathSource = level.spec.lab?.kind === "path" ? level.spec.lab.source : undefined;
  // Path Build choices and the Fix edit count read the board after each change.
  const pathBuild = pathSource ? pathPolicy?.build : undefined;
  const maxEdits = level.spec.type === "fix" ? level.spec.limits.maxEdits : null;
  const pathBoard = useBoardSnapshot(
    model,
    Boolean(pathSource && pathPolicy && (pathBuild || maxEdits !== null)),
  );
  const hasChoices = Boolean(pathSource && pathPolicy && pathBoard);
  const [pathSelection, setPathSelection] = useState<PathSelection | undefined>(() => {
    if (!pathSource || level.spec.type !== "tune" || !pathPolicy) return undefined;
    const saved = roots(model.doc).meta.get("pathSelection") as PathSelection | undefined;
    return saved && validPathSelection(pathSource, saved)
      ? saved
      : initialPathSelection(pathSource);
  });
  // A profile control and its parts show one setting (metal-04: the share of each core).
  // A change in the inspector, or an undo, moves the control to the same profile.
  const mirrorBoard = useBoardSnapshot(
    model,
    Boolean(
      pathSource &&
        pathSelection &&
        pathPolicy?.controlMirrors.some((mirror) => mirror.kind === "configuration"),
    ),
  );
  useEffect(() => {
    if (!pathSource || !pathPolicy || !pathSelection || !mirrorBoard) return;
    const next = selectionFromBoard(mirrorBoard, pathSource, pathPolicy, pathSelection);
    if (next === pathSelection) return;
    setPathSelection(next);
    roots(model.doc).meta.set("pathSelection", next);
  }, [mirrorBoard, pathSource, pathPolicy, pathSelection, model]);
  const { xp, expectReward } = usePlayReward();
  const levelRef = daily ? `daily:${daily.n}` : level.spec.id;
  const [sharing, setSharing] = useState(false);
  const [answer, setAnswer] = useState(() => readAnswer(model, level));
  const [hintTier, setHintTier] = useState(() =>
    Number(roots(model.doc).meta.get("hintTier") ?? 0),
  );
  const [showHint, setShowHint] = useState(false);
  const [busy, setBusy] = useState(false),
    [running, setRunning] = useState(false),
    [error, setError] = useState("");
  const [output, setOutput] = useState<SimOutputSummary | null>(null),
    [reportOpen, setReportOpen] = useState(false);
  const [best, setBest] = useState<PersonalBest | null>(null);
  /** The outbox entry of the last submitted run, for its upload note in the report. */
  const [uploadId, setUploadId] = useState<string | null>(null);
  const [solveSeconds, setSolveSeconds] = useState(0);
  const [metrics, setMetrics] = useState<ReadonlyMap<string, PartGauge>>(new Map());
  const [tick, setTick] = useState(0),
    [speed, setSpeed] = useState(1),
    [message, setMessage] = useState("");
  const [assertive, setAssertive] = useState("");
  const [wave, setWave] = useState(() => Number(roots(model.doc).meta.get("waveIndex") ?? 0));
  const busyRef = useRef(false),
    prepared = useRef(false),
    heat = useRef<ReturnType<typeof listenToRun> | null>(null),
    active = useRef(false),
    edited = useRef(false),
    startedAt = useRef(Date.now());
  const currentBoard = useRef<BoardSnapshot>(simulationSnapshot(model.doc));
  const [waveBoards, setWaveBoards] = useState<Record<number, BoardSnapshot>>(
    () =>
      (roots(model.doc).meta.get("waveBoards") as Record<number, BoardSnapshot> | undefined) ?? {},
  );
  const boardPuzzle = !answer;
  const [pausePending, setPausePending] = useState(false);
  const paused = useCallback(() => setPausePending(false), []);
  // The live check: traffic moves and the target lamps update after every edit.
  const [ambient, setAmbient] = useState<{ source: TrafficSource | null; running: boolean }>({
    source: null,
    running: false,
  });
  const [live, setLive] = useState<TestReport | null>(null);
  const [liveEpoch, setLiveEpoch] = useState(0);
  const [checking, setChecking] = useState(false);
  // A guided level shows the coach card until the player skips it or wins.
  const tutorial = daily ? undefined : tutorials[level.spec.id];
  const [guided, setGuided] = useState(() => Boolean(tutorial) && !tutorialDone(level.spec.id));
  const [ranAfterAdd, setRanAfterAdd] = useState(false);
  const addedPart = useAddedPart(model, level, guided);
  // Wide screens: the full brief shows in the mission card until the first move. Phones open
  // it in a sheet from Details. Answer puzzles ask their question in the brief, so it shows.
  const [briefDock, setBriefDock] = useState(
    () =>
      !initialAnswer(level) &&
      !(tutorial && !tutorialDone(level.spec.id)) &&
      roots(model.doc).meta.get("briefSeen") !== true,
  );
  const [briefSheet, setBriefSheet] = useState(false);
  // Phones: the settings sheet for waves, path settings and build choices.
  const [dockOpen, setDockOpen] = useState(false);
  const [boardPanel, setBoardPanel] = useState<string | null>(null);
  const [boardStatus, setBoardStatus] = useState("");
  const boardApi = useRef<BoardApi | null>(null);
  const submitButton = useRef<HTMLButtonElement>(null);
  const area = useRef<HTMLDivElement>(null);
  const root = useRef<HTMLElement>(null);
  const liveController = useRef<{ dispose: (options?: { pause?: boolean }) => void } | null>(null);
  const history = useHistory(model);
  // The situation and the bill read the board after each change.
  const boardNow = useBoardSnapshot(model, boardPuzzle);
  const selection = useSyncExternalStore(
    useCallback((notify: () => void) => model.selection.subscribe(notify), [model]),
    () => model.selection.peek(),
    () => model.selection.peek(),
  );
  const wide = useWide();
  const hideBrief = useCallback(() => {
    setBriefDock(false);
    roots(model.doc).meta.set("briefSeen", true);
  }, [model]);
  const reportShown = Boolean(reportOpen && output);
  // On easy levels, a calm cue appears if the player has not acted after a few seconds.
  const [attention, setAttention] = useState(false);
  const ambientOn =
    boardPuzzle && !pathSource && !level.spec.survive && !running && !pausePending && !reportOpen;
  useEffect(() => {
    model.editingEnabled.value = !busy && !running && !pausePending;
  }, [model, busy, running, pausePending]);
  /** Survive: the board of each later wave, from the start of that wave. */
  const checkpoints = (): BoardCheckpoint[] =>
    Object.entries(
      level.spec.survive ? { ...waveBoards, [wave]: simulationSnapshot(model.doc) } : {},
    )
      .filter(([index]) => Number(index) > 0)
      .map(
        ([index, board]): BoardCheckpoint => ({
          tick: Math.round(
            (level.spec.survive?.waves[Number(index)]?.at ?? 0) / level.spec.time.tickSeconds,
          ),
          board,
        }),
      )
      .sort((a, b) => a.tick - b.tick);
  /** Path runs: the control selection, and the wave boards of a Survive level. */
  const pathFields = () => {
    const boards = level.spec.survive ? checkpoints() : [];
    return {
      ...(pathSelection ? { pathSelection } : {}),
      ...(boards.length ? { checkpoints: boards } : {}),
    };
  };
  const options = (): RunOptions => ({
    ...(pathSource ? {} : { par: level.par }),
    answer,
    hintTier,
    timeline: true,
    visual: false,
    ...(pathSource ? pathFields() : { checkpoints: checkpoints() }),
  });
  const inputBoard = () => {
    const board = wave === 0 ? simulationSnapshot(model.doc) : (waveBoards[0] ?? given);
    return pathSource && pathPolicy && pathSelection
      ? pathControlBoard(board, pathSource, pathPolicy, pathSelection)
      : board;
  };
  const execute = async (action: () => Promise<void>) => {
    if (busyRef.current) return;
    busyRef.current = true;
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t("play.testFailed"));
      // A failed scored test may have stopped the live preview: start it again.
      setLiveEpoch((value) => value + 1);
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  };
  const resetRun = useCallback(() => {
    prepared.current = false;
    void sim.api.pause().catch(() => {});
    setRunning(false);
    setTick(0);
    setOutput(null);
    setReportOpen(false);
    setMetrics(new Map());
  }, [sim]);
  useEffect(() => {
    active.current = true;
    let first = true;
    const unsubscribe = model.scene.revision.subscribe(() => {
      if (!first) {
        edited.current = true;
        // A note such as "Level reset" is about the last action. A new edit makes it old.
        setMessage("");
      }
      first = false;
      resetRun();
      currentBoard.current = simulationSnapshot(model.doc);
    });
    return () => {
      active.current = false;
      unsubscribe();
    };
  }, [model, resetRun]);
  // The first change to the board is the first move: the brief steps aside.
  useEffect(() => {
    if (!briefDock) return;
    let first = true;
    return model.scene.revision.subscribe(() => {
      if (first) {
        first = false;
        return;
      }
      hideBrief();
    });
  }, [model, briefDock, hideBrief]);
  useEffect(
    () =>
      sim.onMessage((event) => {
        if (event.type === "frame") {
          setTick(event.tick + 1);
          const gauges = frameMetrics(
            event,
            currentBoard.current.parts.map((part) => part.id),
          );
          if (running && prepared.current) heat.current?.(gauges.values());
          setMetrics(gauges);
        } else if (event.type === "paused") {
          setTick(event.tick);
          setRunning(false);
        } else if (event.type === "complete") {
          setRunning(false);
          setOutput(event.output);
        } else if (event.type === "error") {
          setRunning(false);
          setError(t("play.liveStopped"));
        }
      }),
    [sim, t, running],
  );
  const changeAnswer = (value: PlayerAnswer) => {
    resetRun();
    if (value.type === "choose") {
      feedback("pick");
      const ref = level.spec.choose?.simulate[value.option]?.board.board;
      const board = ref ? level.boards[ref] : undefined;
      if (board) {
        const doc = createDocument(board, { levelId: level.spec.id, seed: level.spec.seed });
        model.importFile(exportDocument(doc));
        doc.destroy();
      }
    }
    roots(model.doc).meta.set("answer", value);
    roots(model.doc).meta.set("hintTier", hintTier);
    setAnswer(value);
  };
  const canSubmit =
    !busy &&
    !pausePending &&
    (!pathSource || !pathSelection || validPathSelection(pathSource, pathSelection)) &&
    (answer?.type !== "choose" || !!answer.option) &&
    (answer?.type !== "estimate" || (Number.isFinite(answer.value) && answer.value >= 0));
  const prepare = async () => {
    if (prepared.current) return;
    currentBoard.current = inputBoard();
    await sim.api.setBoard(currentBoard.current);
    heat.current = listenToRun();
    prepared.current = true;
  };
  const submit = () =>
    execute(async () => {
      if (!canSubmit) return;
      feedback("run");
      const upload = beginPlayUpload();
      const signedIn = Boolean(getPlayer());
      // The scored test owns the simulator: the live preview stops first.
      liveController.current?.dispose();
      liveController.current = null;
      if (addedPart) setRanAfterAdd(true);
      setUploadId(null);
      setRunning(false);
      currentBoard.current = inputBoard();
      await sim.api.setBoard(currentBoard.current);
      prepared.current = false;
      const result = await sim.api.run(options());
      if (!active.current) return;
      // The player can reload as soon as the verdict appears.
      const storageFailed = () => {
        if (active.current) setError(t("play.queueFailed"));
      };
      try {
        await save();
      } catch {
        storageFailed();
      }
      if (!active.current) return;
      const before = await localDB()
        .then((db) => db.get("progress", levelRef))
        .catch(() => undefined);
      if (!active.current) return;
      runFeedback(result, boardPuzzle);
      expectReward(result.report.pass && !before?.firstPassAt);
      setBest(personalBest(before, result.report));
      setSolveSeconds(Math.max(0, (Date.now() - startedAt.current) / 1000));
      const hash = result.hash.join(":");
      await recordProgress(levelRef, result.report, hash).catch(storageFailed);
      const body: ApiTypes["RunRequest"] = {
        levelRef,
        board: currentBoard.current,
        seed: level.spec.seed,
        mode: daily ? "daily" : "ranked",
        clientReport: result.report,
        durationMs: Math.max(0, Date.now() - startedAt.current),
        hintTier,
        answer,
        ...(pathSource ? pathFields() : { checkpoints: options().checkpoints ?? [] }),
      };
      // A guest can leave the report at once to sign in and claim the win.
      if (accountsEnabled && !signedIn && !daily && result.report.pass)
        await keepGuestRun(hash, body).catch(storageFailed);
      if (!active.current) return;
      setOutput(result);
      setReportOpen(true);
      hideBrief();
      setShowHint(false);
      setTick(result.report.ticksCompleted);
      setAssertive(resultLine(t, result, level, true));
      if (tutorial && result.report.pass) {
        finishTutorial(level.spec.id);
        setGuided(false);
      }
      const frame = result.finalFrame;
      if (frame)
        setMetrics(
          new Map(
            result.timeline.partIds.flatMap((id, index) =>
              frame.parts[index] ? [[id, frame.parts[index]]] : [],
            ),
          ),
        );
      daily?.onResult(result.report);
      if (accountsEnabled) {
        await upload(body, daily ? crypto.randomUUID() : hash)
          .then((id) => {
            if (active.current) setUploadId(id);
          })
          .catch(() => setError(t("play.queueFailed")));
      }
    });
  const runTakesOver = useRef(false);
  // The live preview: after every change the board runs by itself and the goal chips update.
  // Only Run grades the board and opens the report.
  // biome-ignore lint/correctness/useExhaustiveDependencies: A new epoch restarts the preview after a failed test.
  useEffect(() => {
    if (!ambientOn) return;
    runTakesOver.current = false;
    const view = {
      trafficSource: (source?: TrafficSource | null) =>
        setAmbient((value) => ({ ...value, source: source ?? null })),
      trafficControl: (value: boolean) => setAmbient((state) => ({ ...state, running: value })),
      metrics: (value: ReadonlyMap<string, PartGauge>) => setMetrics(value),
    };
    const controller = homeLive(
      sim,
      view,
      { par: level.par },
      {
        busy: setChecking,
        error: () => {},
        report: (result, _board, current) => {
          if (!current()) return;
          setLive(result?.report ?? null);
        },
      },
      level.spec.span,
    );
    liveController.current = controller;
    let checked = false;
    const stop = model.scene.revision.subscribe(() => {
      checked = true;
      void controller.check(simulationSnapshot(model.doc));
    });
    if (!checked) void controller.check(simulationSnapshot(model.doc));
    return () => {
      stop();
      controller.dispose({ pause: !runTakesOver.current });
      if (liveController.current === controller) liveController.current = null;
      runTakesOver.current = false;
      setAmbient({ source: null, running: false });
    };
  }, [ambientOn, sim, model, level, liveEpoch]);
  useEffect(() => {
    const parts = level.spec.type === "tune" ? [] : level.spec.limits.allowedParts;
    if (!boardPuzzle || guided || level.spec.difficulty > 1 || parts.length === 0) return;
    let shown = false;
    const timer = setTimeout(() => {
      if (edited.current) return;
      const first = parts[0];
      const target = first ? boardApi.current?.suggest(first) : undefined;
      boardApi.current?.hint(target?.linkId ? { linkId: target.linkId } : null);
      shown = true;
      setAttention(true);
    }, 4000);
    const stop = model.scene.revision.subscribe(() => {
      if (!edited.current || !shown) return;
      boardApi.current?.hint(null);
      setAttention(false);
    });
    return () => {
      clearTimeout(timer);
      stop();
      boardApi.current?.hint(null);
    };
  }, [boardPuzzle, guided, level, model]);
  const run = () =>
    pathSource
      ? submit()
      : execute(async () => {
          if (running) {
            setPausePending(boardPuzzle);
            try {
              await sim.api.pause();
              setRunning(false);
            } catch (error) {
              setPausePending(false);
              throw error;
            }
            return;
          }
          feedback("run");
          await prepare();
          hideBrief();
          // The live check steps aside without pausing the run that now owns the simulator.
          runTakesOver.current = true;
          await sim.api.start({ ...options(), speed });
          setRunning(true);
          setReportOpen(false);
        });
  const changeSpeed = (value: number) => {
    setSpeed(value);
    if (running) {
      try {
        sim.api.setSpeed(value);
      } catch {
        // The run ended between the press and the call.
      }
    }
  };
  const replay = (at: number, part?: string | null) =>
    execute(async () => {
      await sim.api.pause();
      setRunning(false);
      const frame = await sim.api.scrubTo(at);
      setTick(frame.tick + 1);
      setMetrics(
        new Map(
          (output?.timeline.partIds ?? currentBoard.current.parts.map((item) => item.id)).flatMap(
            (id, index) => (frame.parts[index] ? [[id, frame.parts[index]]] : []),
          ),
        ),
      );
      setReportOpen(false);
      if (part) model.select([part]);
    });
  const hint = () => {
    const tier = Math.min(3, hintTier + (showHint ? 1 : hintTier === 0 ? 1 : 0));
    setHintTier(tier);
    roots(model.doc).meta.set("hintTier", tier);
    setShowHint(true);
    setBriefDock(false);
  };
  const reset = () => {
    const doc = createDocument(given, { levelId: level.spec.id, seed: level.spec.seed });
    model.importFile(exportDocument(doc));
    doc.destroy();
    roots(model.doc).meta.set("hintTier", hintTier);
    roots(model.doc).meta.set("briefSeen", true);
    setAnswer(initialAnswer(level));
    setWave(0);
    setWaveBoards({});
    if (pathSource && pathSelection) setPathSelection(initialPathSelection(pathSource));
    setRanAfterAdd(false);
    setDockOpen(false);
    setShowHint(false);
    startedAt.current = Date.now();
    setMessage(t("play.resetDone"));
  };
  const share = () => setSharing(true);
  /** "Show me" from the coach: close the report, select the first part of the type, fly there. */
  const showPart = (type: string) => {
    const part = currentBoard.current.parts.find(
      (item) => item.type === type && model.scene.nodes.has(item.id),
    );
    if (!part) return;
    model.select([part.id]);
    closeReport("board");
    // After the report closes, the visible board area is final.
    requestAnimationFrame(() => requestAnimationFrame(() => boardApi.current?.show(part.id)));
  };
  const changeWave = (index: number) => {
    const boards = { ...waveBoards, [wave]: simulationSnapshot(model.doc) };
    const previous = Object.keys(boards)
      .map(Number)
      .filter((value) => value <= index)
      .sort((a, b) => b - a)[0];
    const board = boards[index] ?? boards[previous ?? 0] ?? given;
    const doc = createDocument(board, { levelId: level.spec.id, seed: level.spec.seed });
    model.importFile(exportDocument(doc));
    doc.destroy();
    boards[index] = board;
    setWaveBoards(boards);
    setWave(index);
    roots(model.doc).meta.set("waveBoards", boards);
    roots(model.doc).meta.set("waveIndex", index);
    roots(model.doc).meta.set("hintTier", hintTier);
  };
  // Tune levels open on the part the player is meant to adjust.
  const tunePart =
    level.spec.type === "tune"
      ? (Object.keys(level.spec.tuneControls?.parts ?? {})[0] ??
        level.spec.given.parts.find((part) => level.spec.limits.allowedParts.includes(part.type))
          ?.id)
      : undefined;
  const partLabel = (id: string | null) => {
    if (!id) return t("play.system");
    const node = model.scene.nodes.get(id);
    if (node) return node.label || partTitle(t, node.type);
    const link = model.scene.links.get(id);
    if (link) {
      const from = model.scene.nodes.get(link.from.node),
        to = model.scene.nodes.get(link.to.node);
      const name = (part: typeof from) =>
        part ? part.label || partTitle(t, part.type) : t("play.part");
      return t("play.traceName", { from: name(from), to: name(to) });
    }
    return t("play.part");
  };
  const closeReport = (focus: "submit" | "board") => {
    setReportOpen(false);
    requestAnimationFrame(() => {
      if (focus === "submit" && submitButton.current && !submitButton.current.disabled)
        submitButton.current.focus();
      else document.querySelector<HTMLElement>(".game .board-surface")?.focus();
    });
  };
  // Esc closes the report first and returns focus to the test button (A11Y-05).
  useEffect(() => {
    if (!reportShown) return;
    const key = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      if (document.querySelector("dialog:modal")) return;
      event.preventDefault();
      closeReport("submit");
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  });
  // Goals show the last result we know: the scored test, else the live check.
  const shown = output?.report ?? live;
  const trayParts =
    boardPuzzle && level.spec.type !== "tune"
      ? suggestedParts?.length
        ? suggestedParts
        : level.spec.limits.allowedParts
      : [];
  const selected = [...selection].find(
    (id) => model.scene.nodes.has(id) || model.scene.links.has(id),
  );
  // An estimate is graded on its number, so the board goals would only distract.
  const showGoals = boardPuzzle || answer?.type === "choose";
  const submitLabel = busy ? t("play.testing") : boardPuzzle ? t("play.run") : t("play.check");
  // The live preview meets every goal: Run is the next step.
  const ready = boardPuzzle && !output && !busy && Boolean(live?.pass);
  const seconds = tick * level.spec.time.tickSeconds;
  const clockText = tick > 0 && (running || output) && !reportShown ? clock(seconds) : "";
  // Survive: the wave timer shows which wave the run is in.
  const runWave = level.spec.survive
    ? level.spec.survive.waves.filter((item) => item.at <= seconds).length
    : 0;
  // An undo note gives way to the run state and the ready hint, which come after it.
  const undoNote = boardStatus !== "" && boardStatus === model.announcement.peek();
  const coachShown = Boolean(tutorial) && guided && !reportShown;
  const statusLine =
    error ||
    message ||
    (undoNote ? "" : boardStatus) ||
    (coachShown && addedPart && ready ? t("play.coach.cachePlaced") : "") ||
    (running
      ? level.spec.survive && runWave > 0
        ? t("play.runningWave", { n: runWave, total: level.spec.survive.waves.length })
        : t("play.running")
      : pausePending
        ? t("play.pausing")
        : ready && !reportShown
          ? t("play.ready")
          : boardStatus);
  // Settings that sit in the side panel (wide) or in a sheet over the dock (phones).
  const hasSettings = Boolean(level.spec.survive || (pathSource && pathSelection) || hasChoices);
  const panelContent = boardPuzzle && Boolean(showHint || selected || hasSettings);
  const panelShown = panelContent && !reportShown && (wide || showHint || selected || dockOpen);
  const steps = new Set<string>([
    ...(addedPart ? ["add"] : []),
    ...(addedPart && ranAfterAdd ? ["run"] : []),
  ]);
  const guideShown = coachShown && !addedPart && !busy && !running && !selected;
  const placingFirst = coachShown && !addedPart;
  // The initial HTML records a press during the simulator startup.
  useEffect(() => {
    if (!tutorial || !document.documentElement.hasAttribute("data-place-cache")) return;
    document.documentElement.removeAttribute("data-place-cache");
    if (placingFirst) root.current?.querySelector<HTMLButtonElement>(".tray-part")?.click();
  }, [tutorial, placingFirst]);
  usePlayKeys({
    root,
    submitButton,
    reportShown,
    showHint,
    dockOpen,
    blocked: Boolean(boardPanel || busy || running),
    submitOnEnter: !placingFirst && canSubmit,
    hideHint: () => setShowHint(false),
    hideSettings: () => setDockOpen(false),
  });
  // A guided level keeps the board clear after the part lands: the next step is Run.
  useEffect(() => {
    if (guided && addedPart) model.select([]);
  }, [guided, addedPart, model]);
  // The guide trace marches while the first step is open.
  useEffect(() => {
    if (!guideShown || !tutorial) return;
    const timer = setTimeout(() => boardApi.current?.hint({ linkId: tutorial.trace }), 0);
    return () => {
      clearTimeout(timer);
      boardApi.current?.hint(null);
    };
  }, [guideShown, tutorial]);
  // The board fits in the part that no floating panel covers: the top bar and the mission
  // card above, the dock below, the side panels at the sides (wide) or the sheets (phones).
  // biome-ignore lint/correctness/useExhaustiveDependencies: The panel and report state are the triggers.
  useLayoutEffect(() => {
    const element = area.current,
      section = root.current;
    if (!element || !section) return;
    let last = "";
    const visible = (node: Element | null): DOMRect | null => {
      if (!(node instanceof HTMLElement) || node.offsetParent === null) return null;
      const rect = node.getBoundingClientRect();
      return rect.width > 0 && rect.height > 0 ? rect : null;
    };
    const update = () => {
      const box = element.getBoundingClientRect();
      const pick = (selector: string) => visible(section.querySelector(selector));
      const bar = pick(".game-top"),
        start = pick(".hud-start"),
        panel = pick(".game-panel"),
        report = pick(".play-report"),
        foot = pick(wide ? ".play-dock" : ".play-foot");
      let top = bar ? bar.bottom - box.top : 0,
        left = 0,
        right = 0,
        bottom = foot ? box.bottom - foot.top : 0;
      // Phones: the status line comes and goes with each run, pause and check. Its row does
      // not count, so the board does not fit again, and move, after each pause.
      const status = wide || coachShown ? null : pick(".play-foot > .play-status");
      const footNode = section.querySelector(".play-foot");
      if (status && foot && footNode)
        bottom -= status.height + (Number.parseFloat(getComputedStyle(footNode).rowGap) || 0);
      if (wide) {
        if (start) left = start.right - box.left;
        const side = report ?? panel;
        if (side)
          right =
            box.width -
            (section.querySelector<HTMLElement>(report ? ".play-report" : ".game-panel")
              ?.offsetLeft ?? side.left);
      } else {
        if (start) top = Math.max(top, start.bottom - box.top);
        if (report) bottom = Math.max(bottom, report.height);
      }
      const key = [top, left, right, bottom].map((value) => Math.max(0, Math.round(value)));
      const text = key.join(":");
      if (text === last) return;
      last = text;
      element.style.setProperty("--board-occluded-top", `${key[0]}px`);
      element.style.setProperty("--board-occluded-left", `${key[1]}px`);
      element.style.setProperty("--board-occluded-right", `${key[2]}px`);
      element.style.setProperty("--board-occluded-bottom", `${key[3]}px`);
      boardApi.current?.refit();
    };
    update();
    const observer = new ResizeObserver(update);
    observer.observe(element);
    for (const node of section.querySelectorAll(
      ".game-top, .hud-start, .game-panel, .play-report, .play-dock, .play-foot",
    ))
      observer.observe(node);
    return () => observer.disconnect();
  }, [wide, panelShown, reportShown, selected, briefDock, showHint, coachShown]);
  const menu: MenuItem[] = [
    {
      id: "reset",
      label: t("play.startOver"),
      icon: "reset",
      run: reset,
      disabled: busy,
    },
    ...(boardPuzzle && !pathSource
      ? ([
          {
            id: "watch",
            label: running ? t("play.pause") : t("play.watchRun"),
            icon: running ? "pause" : "run",
            run: () => void run(),
            disabled: busy && !running,
          },
          {
            id: "speed",
            label: t("play.speedMenu", { speed }),
            icon: "step",
            run: () => changeSpeed(nextSpeed(speed)),
            keepOpen: true,
          },
        ] satisfies MenuItem[])
      : []),
    ...(boardPuzzle
      ? ([
          {
            id: "fit",
            label: t("board.fit"),
            icon: "fit",
            run: () => boardApi.current?.fit(),
            narrowOnly: true,
          },
          {
            // Phones have no keyboard shortcut for the command palette.
            id: "commands",
            label: t("keys.palette.title"),
            icon: "inspect",
            run: () => boardApi.current?.openPanel("commands"),
            narrowOnly: true,
          },
          {
            id: "parts",
            label: t("board.boardParts"),
            icon: "list",
            run: () => boardApi.current?.openPanel("parts"),
          },
          {
            id: "help",
            label: t("board.keyboardHelp"),
            icon: "keys",
            run: () => boardApi.current?.openPanel("help"),
          },
          {
            id: "import",
            label: t("board.importFile"),
            icon: "upload",
            run: () => boardApi.current?.importFile(),
            disabled: busy || running || level.spec.type === "tune" || Boolean(pathSource),
          },
          {
            id: "export",
            label: t("board.export"),
            icon: "download",
            run: () => boardApi.current?.exportFile(),
          },
          {
            id: "save",
            label: t("board.saveLocal"),
            icon: "file",
            run: () => boardApi.current?.saveLocal(),
          },
        ] satisfies MenuItem[])
      : []),
  ];
  const brief = <Brief level={level} words={words} catalog={catalog} />;
  const hintCard = showHint && (
    <aside className="play-hint" id="play-hint" aria-label={t("play.hint")}>
      <p>
        <strong>{t("play.hintTier", { tier: hintTier })}</strong> {words.hints[hintTier - 1]}
      </p>
      <div className="play-hint-actions">
        {hintTier < 3 && (
          <button className="btn btn-text" type="button" onClick={hint}>
            {t("play.nextHint")}
          </button>
        )}
        <button
          className="board-icon"
          type="button"
          onClick={() => setShowHint(false)}
          aria-label={t("play.closeHint")}
        >
          <Icon name="close" />
        </button>
      </div>
      {hintTier === 3 && <p className="play-hint-note">{t("play.hintCost")}</p>}
    </aside>
  );
  const waveBudget =
    level.spec.survive &&
    (level.spec.limits.budgetUsdPerMonth ?? 0) +
      level.spec.survive.waves.slice(0, wave + 1).reduce((sum, item) => sum + item.budgetGrant, 0);
  const levelBudget = level.spec.limits.budgetUsdPerMonth;
  const budgetNow = typeof waveBudget === "number" ? waveBudget : levelBudget;
  const family = (type: string) => catalog.find((part) => part.id === type)?.family;
  // The situation: traffic, the part that limits flow and the bill, from the level
  // data and the live check.
  const situation =
    boardPuzzle && boardNow && hasSituation(level) ? (
      <Situation
        level={level}
        board={boardNow}
        catalog={catalog}
        prices={prices}
        report={shown}
        budget={budgetNow}
        label={partLabel}
      />
    ) : null;
  const activeWave = level.spec.survive?.waves[wave];
  const traffic = level.spec.traffic.classes;
  const waveRate =
    !pathSource &&
    activeWave &&
    traffic.length &&
    traffic.every(({ rate }) => rate.curve === "flat")
      ? traffic.reduce((sum, item) => sum + item.rate.base, 0) * activeWave.rateFactor
      : null;
  const waves = level.spec.survive && (
    <section className="wave-controls" aria-label={t("play.waves")}>
      <label>
        <span>
          {activeWave && waveRate !== null
            ? t("play.wave.load", {
                rate: metricValue("throughput", waveRate),
                time: clock(activeWave.at),
              })
            : t("play.buildFor")}
        </span>
        <select
          aria-label={t("play.buildFor")}
          value={wave}
          disabled={busy || running}
          onChange={(event) => changeWave(Number(event.target.value))}
        >
          {level.spec.survive.waves.map((item, index) => (
            <option key={item.at} value={index}>
              {pathSource
                ? t("play.path.waveOption", { n: index + 1, at: clock(item.at) })
                : t("play.waveOption", {
                    n: index + 1,
                    at: clock(item.at),
                    factor: item.rateFactor,
                  })}
            </option>
          ))}
        </select>
      </label>
      <p>
        {pathSource
          ? t("play.path.waveHelp")
          : t("play.waveBudget", { budget: metricValue("cost", waveBudget || 0) })}
      </p>
      <button
        className="btn btn-text"
        type="button"
        disabled={busy || running}
        onClick={() => {
          const boards = { ...waveBoards, [wave]: simulationSnapshot(model.doc) };
          setWaveBoards(boards);
          roots(model.doc).meta.set("waveBoards", boards);
          resetRun();
          setMessage(t("play.waveSaved", { n: wave + 1 }));
        }}
      >
        {t("play.saveWave", { n: wave + 1 })}
      </button>
    </section>
  );
  const path = pathSource && pathSelection && (
    <section className="path-panel" aria-label={t("play.pathSettings")}>
      <PathControls
        source={pathSource}
        selection={pathSelection}
        disabled={busy || running}
        names={words.options}
        t={t}
        change={(value) => {
          setPathSelection(value);
          resetRun();
          if (validPathSelection(pathSource, value)) {
            roots(model.doc).meta.set("pathSelection", value);
            const next =
              pathPolicy &&
              mirroredBoard(simulationSnapshot(model.doc), pathSource, pathPolicy, value);
            if (next && pathPolicy)
              try {
                applyBoard(model, next, pathPolicy.baseline);
              } catch (cause) {
                setError(cause instanceof Error ? cause.message : t("play.testFailed"));
              }
            void save();
          }
        }}
      />
    </section>
  );
  /** Path choices name parts by their kind, with a number when two share it. */
  const choiceLabel = (id: string) => {
    const base = pathPolicy?.baseline;
    const row =
      base?.parts.find((part) => part.id === id) ?? base?.zones.find((zone) => zone.id === id);
    const node = model.scene.nodes.get(id);
    if (node?.label) return node.label;
    const type = node?.type ?? row?.type;
    if (!type) return t("play.part");
    const same = [...(base?.parts ?? []), ...(base?.zones ?? [])].filter(
      (item) => item.type === type,
    );
    const at = same.findIndex((item) => item.id === id);
    return same.length > 1 && at >= 0
      ? t("play.path.partNumber", { name: partTitle(t, type), n: at + 1 })
      : partTitle(t, type);
  };
  const decisions = pathSource && pathPolicy && pathBoard && (
    <section className="path-panel" aria-label={t("play.path.choices")}>
      <PathBuild
        board={pathBoard}
        given={pathPolicy.baseline}
        policy={pathBuild ?? {}}
        source={pathSource}
        catalog={catalog}
        prices={prices}
        names={words.options}
        partLabel={choiceLabel}
        edits={
          maxEdits === null
            ? null
            : { count: editCount(level.spec.given, pathBoard), max: maxEdits }
        }
        disabled={busy || running}
        t={t}
        change={(next) => {
          try {
            applyBoard(model, next, pathPolicy.baseline);
            hideBrief();
            void save();
          } catch (cause) {
            setError(cause instanceof Error ? cause.message : t("play.testFailed"));
          }
        }}
      />
    </section>
  );
  const parts =
    coachShown && addedPart ? null : trayParts.length > 0 ? (
      <section className="dock-parts" aria-labelledby="parts-title">
        <h2 id="parts-title" className="sr-only">
          {t("board.parts")}
        </h2>
        <Tray
          parts={trayParts}
          api={boardApi}
          disabled={busy || running}
          attention={attention}
          catalog={catalog}
          costs={Object.fromEntries(
            trayParts.map((type) => [
              type,
              trayCost(type, level.spec, catalog, prices, tutorial?.trace),
            ]),
          )}
          // On small screens the board keeps its room: settings open on a tap.
          onAdded={() => {
            hideBrief();
            if (!wide) model.select([]);
          }}
        />
      </section>
    ) : level.spec.type === "tune" && !pathSource && !selected ? (
      <p className="dock-tip">{t("play.tapPart")}</p>
    ) : null;
  const selectedSpec = selected
    ? model.catalog.get(model.scene.nodes.get(selected)?.type ?? "")
    : undefined;
  const tested = selectedSpec && testedSettings?.[selectedSpec.id];
  const primary = useMemo(
    () =>
      selectedSpec && !pathSource && !level.spec.tuneControls
        ? levelSettings(level.spec, words.hints, selectedSpec, tested)
        : undefined,
    [level.spec, words.hints, selectedSpec, tested, pathSource],
  );
  const inspector = selected ? (
    <Inspector
      key={selected}
      model={model}
      id={selected}
      primary={primary}
      fixedTopology={level.spec.type === "tune" || Boolean(pathSource)}
      disabled={busy || running}
      done={() => model.select([])}
      failed={setError}
      linkLock={
        level.spec.limits.linkLock
          ? { lock: level.spec.limits.linkLock, given: level.spec.given }
          : null
      }
      knobs={
        pathSource
          ? null
          : tuneKnobs(level.spec, selected, (type) => model.catalog.get(type), tested)
      }
      start={level.spec.given.parts.find((part) => part.id === selected)?.props}
    />
  ) : null;
  const submitControl = (
    <button
      ref={submitButton}
      className={`btn ${reportShown || placingFirst ? "btn-text" : "btn-primary"} play-run`}
      type="button"
      disabled={!canSubmit}
      data-ready={ready || undefined}
      onClick={() => void submit()}
      aria-keyshortcuts="Control+Enter Meta+Enter"
    >
      {boardPuzzle && <Icon name="run" />}
      <span>{submitLabel}</span>
    </button>
  );
  // Wide: the coach card sits under the mission card and the panel on the right. Phones:
  // both sit over the dock, so the board center stays clear.
  const coach = coachShown && tutorial && (
    <Coach
      tutorial={tutorial}
      done={steps}
      guide={guideShown}
      api={boardApi}
      model={model}
      skip={() => {
        finishTutorial(level.spec.id);
        setGuided(false);
      }}
      cause={addedPart ? null : coachCause(level, catalog, t)}
      part={
        trayParts[0]
          ? { name: partTitle(t, trayParts[0]), glyph: partGlyph(family(trayParts[0])) }
          : null
      }
    />
  );
  const panel = panelShown && (
    <aside className="game-panel" aria-label={t("play.levelPanel")}>
      {hintCard}
      {(wide || dockOpen || selected) && (
        <>
          {(wide || !selected) && waves}
          {path}
          {decisions}
        </>
      )}
      {inspector}
    </aside>
  );
  const settingsLabel = hasChoices
    ? t("play.path.choicesButton")
    : level.spec.survive
      ? t("play.waves")
      : t("play.pathSettings");
  return (
    <section
      ref={root}
      className={`game ${boardPuzzle ? "game-board" : "game-answer"}`}
      aria-label={t("play.region")}
      data-guided={placingFirst ? "place" : coachShown ? "run" : undefined}
      data-report={reportShown ? (output?.report.pass ? "pass" : "fail") : undefined}
      data-selected={selected ? "true" : undefined}
      data-running={running || undefined}
      data-busy={busy || checking || pausePending ? "true" : undefined}
      data-panel={panelShown || undefined}
      data-board-panel={boardPanel === "parts" || boardPanel === "help" ? boardPanel : undefined}
      onKeyDown={(event) => {
        if (
          event.defaultPrevented ||
          event.nativeEvent.isComposing ||
          event.nativeEvent.keyCode === 229
        )
          return;
        if (reportShown || isEditableTarget(event.target)) return;
        if ((event.metaKey || event.ctrlKey) && event.key === "Enter") {
          event.preventDefault();
          if (canSubmit) void submit();
        } else if (
          event.target instanceof Element &&
          event.target.getAttribute("role") === "application"
        ) {
          if (event.metaKey || event.ctrlKey || event.altKey) return;
          const key = event.key.toLowerCase();
          if ((!event.shiftKey && key === "k") || event.code === "Space") {
            event.preventDefault();
            void run();
          } else if (key === "j" || key === "l") {
            event.preventDefault();
            changeSpeed(stepSpeed(speed, key === "j" ? -1 : 1));
          } else if (event.shiftKey && key === "k") {
            event.preventDefault();
            changeSpeed(1);
          }
        }
      }}
    >
      <header className="game-top" inert={reportShown}>
        {daily ? (
          <button
            type="button"
            className="play-back"
            onClick={daily.back}
            aria-label={t("daily.return")}
          >
            <Icon name="back" />
          </button>
        ) : (
          <a
            className="play-back"
            href={`/map#${level.spec.id}`}
            aria-label={t("play.backToLevels")}
          >
            <Icon name="back" />
          </a>
        )}
        <PlayTitle title={words.title} where={where ?? defaultWhere(level)} position={position} />
        <div className="game-actions">
          <PlaySound />
          {boardPuzzle && (
            <>
              <button
                className="board-icon"
                type="button"
                onClick={() => model.undo()}
                disabled={!history.canUndo}
                data-idle={(!history.canUndo && !history.canRedo) || undefined}
                aria-label={t("board.undo")}
                title={t("board.undo")}
                aria-keyshortcuts="Control+Z Meta+Z"
              >
                <Icon name="undo" />
              </button>
              <button
                className="board-icon"
                type="button"
                onClick={() => model.redo()}
                disabled={!history.canRedo}
                data-idle={(!history.canUndo && !history.canRedo) || undefined}
                aria-label={t("board.redo")}
                title={t("board.redo")}
                aria-keyshortcuts="Control+Shift+Z Meta+Shift+Z"
              >
                <Icon name="redo" />
              </button>
            </>
          )}
          <button
            className="btn btn-text play-hint-button"
            type="button"
            disabled={busy}
            onClick={hint}
            aria-expanded={showHint}
            aria-controls={showHint ? "play-hint" : undefined}
          >
            <Icon name="hint" />
            <span className="play-hint-label">{t("play.hint")}</span>
          </button>
          <PlayMenu label={t("play.more")} items={menu} />
        </div>
      </header>
      {boardPuzzle ? (
        <>
          <div className="game-stage" ref={area} inert={reportShown}>
            <BoardControls
              chrome="game"
              api={boardApi}
              onStatus={setBoardStatus}
              onPanel={setBoardPanel}
              model={model}
              save={save}
              title={t("play.board")}
              labels={labels}
              prices={prices}
              allowedParts={trayParts}
              fixedTopology={level.spec.type === "tune" || Boolean(pathSource)}
              primaryActions={false}
              viewControls={false}
              metrics={metrics}
              trafficSource={running ? sim : ambient.source}
              span={level.spec.span}
              running={running || ambient.running}
              speed={running ? speed : 1}
              onPaused={paused}
              focusPart={pathSource ? undefined : tunePart}
              guidedTrace={placingFirst ? tutorial?.trace : undefined}
            />
          </div>
          <div className="game-hud" inert={reportShown}>
            <div className="hud-start">
              <MissionCard
                words={words}
                level={level}
                report={shown}
                testing={checking || busy}
                open={wide && briefDock}
                details={brief}
                situation={situation}
                budget={budgetNow}
                toggle={() => {
                  if (!wide) setBriefSheet(true);
                  else if (briefDock) hideBrief();
                  else setBriefDock(true);
                }}
              />
              {wide && coach}
            </div>
            {wide && panel}
            <span className="play-zoom">
              <button
                className="board-icon"
                type="button"
                aria-label={t("board.zoomIn")}
                title={t("board.zoomIn")}
                onClick={() => boardApi.current?.zoom("in")}
              >
                <Icon name="plus" />
              </button>
              <ZoomReadout model={model} label={t("board.zoom")} />
              <button
                className="board-icon"
                type="button"
                aria-label={t("board.zoomOut")}
                title={t("board.zoomOut")}
                onClick={() => boardApi.current?.zoom("out")}
              >
                <Icon name="minus" />
              </button>
              <button
                className="board-icon"
                type="button"
                aria-label={t("board.fit")}
                title={t("board.fit")}
                onClick={() => boardApi.current?.fit()}
              >
                <Icon name="fit" />
              </button>
            </span>
          </div>
        </>
      ) : (
        <div className="game-stage" ref={area} inert={reportShown}>
          <AnswerStage
            level={level}
            words={words}
            catalog={catalog}
            answer={answer}
            change={changeAnswer}
            disabled={busy || running}
            announce={setMessage}
            hint={hintCard}
            showGoals={showGoals}
            report={shown}
            testing={checking || busy}
            output={output}
            reveal={reportShown}
          />
        </div>
      )}
      {reportShown && output && (
        <Report
          output={output}
          level={level}
          words={words}
          next={next}
          best={best}
          xp={xp}
          dailyBack={daily?.back}
          solveSeconds={solveSeconds}
          levelRef={levelRef}
          close={(focus) => {
            if (focus === "board") {
              const host = output.report.limits.find(
                (item) => !item.pass && item.kind === "hostCapacity",
              )?.partIds[0];
              const part =
                currentBoard.current.parts.find(
                  (item) => host && item.parent === host && !model.isLocked(item.id),
                )?.id ??
                tunePart ??
                output.report.bottleneck?.chain.find(
                  (item) => item.partId && !model.isLocked(item.partId),
                )?.partId ??
                currentBoard.current.parts.find(
                  (item) => !model.isLocked(item.id) && !item.type.startsWith("client."),
                )?.id;
              if (pathSource) setDockOpen(true);
              else if (part) model.select([part]);
            }
            closeReport(focus);
          }}
          replay={(at, part) => void replay(at, part)}
          hint={() => {
            closeReport("submit");
            hint();
          }}
          partLabel={partLabel}
          partType={(id) => model.scene.nodes.get(id)?.type ?? null}
          accountSync={accountsEnabled}
          uploadId={uploadId}
          coach={
            accountsEnabled && !pathSource
              ? {
                  request: coachRequest(
                    levelRef,
                    currentBoard.current.parts,
                    output.postmortem,
                    hintTier,
                  ),
                  hasPart: (type) =>
                    currentBoard.current.parts.some(
                      (item) => item.type === type && model.scene.nodes.has(item.id),
                    ),
                  show: showPart,
                }
              : null
          }
          answer={answer}
          bill={
            hasSituation(level)
              ? {
                  board: boardNow ?? currentBoard.current,
                  catalog,
                  budget: budgetNow,
                  label: partLabel,
                }
              : null
          }
          {...(pathSource || !accountsEnabled ? {} : { share })}
        />
      )}
      <div className="play-foot" inert={reportShown}>
        {!wide && panel}
        {!wide && coach}
        <p className="play-status" role="status" data-error={error ? "true" : undefined}>
          {statusLine}
        </p>
        <div className="play-dock">
          {parts}
          {hasSettings && !wide && (
            <button
              className="btn btn-secondary play-settings"
              aria-label={settingsLabel}
              type="button"
              aria-expanded={dockOpen && !selected}
              disabled={busy || running}
              onClick={() => {
                if (selected) model.select([]);
                setDockOpen(Boolean(selected) || !dockOpen);
              }}
            >
              <Icon name="tune" />
              {level.spec.survive ? (
                <span className="play-wave-name">{t("play.wave.current", { n: wave + 1 })}</span>
              ) : (
                <span>{settingsLabel}</span>
              )}
            </button>
          )}
          {(running || pausePending || clockText) && boardPuzzle && !pathSource && (
            <span className="play-transport-group">
              {clockText && (
                <span className="play-clock tabular" aria-hidden="true">
                  {clockText}
                </span>
              )}
              {(running || pausePending) && (
                <button
                  className="btn btn-secondary play-transport"
                  type="button"
                  disabled={pausePending}
                  onClick={() => void run()}
                  aria-keyshortcuts="K Space"
                >
                  <Icon name="pause" />
                  <span>{t("play.pause")}</span>
                </button>
              )}
            </span>
          )}
          {submitControl}
        </div>
      </div>
      <p className="sr-only" aria-live="assertive">
        {assertive}
      </p>
      {briefSheet && (
        <Sheet
          title={words.title}
          onClose={() => setBriefSheet(false)}
          className="play-brief-sheet"
        >
          {situation && <div className="play-brief-situation">{situation}</div>}
          <div className="mission">{brief}</div>
        </Sheet>
      )}
      {sharing && (
        <Suspense fallback={<p>{t("play.openingShare")}</p>}>
          <ShareSheet
            title={words.title}
            close={() => setSharing(false)}
            draft={authoredShareDraft(
              {
                levelRef,
                board: inputBoard(),
                seed: level.spec.seed,
                answer,
                checkpoints: options().checkpoints ?? [],
              },
              daily?.n,
            )}
          />
        </Suspense>
      )}
    </section>
  );
}
