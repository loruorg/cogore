import {
  BoardModel,
  type CatalogDefaults,
  createDocument,
  exportDocument,
  openLocalBoard,
  propertyDefaults,
  roots,
  simulationSnapshot,
} from "@cogore/board";
import { type Locale, type MessageKey, type Messages, message } from "@cogore/i18n";
import type {
  BoardSnapshot,
  BuiltChallenge,
  PartGauge,
  PartSpec,
  PriceTable,
  SimOutputSummary,
} from "@cogore/schema";
import { createSimulator, type SimulatorClient } from "@cogore/sim";
import type { WorkQueueReply } from "@cogore/sim/api";
import {
  type CSSProperties,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { Icon } from "../../components/Icon";
import { feedback } from "../../lib/feedback";
import { format, type MessageValues, type Translate } from "../../lib/i18n";
import {
  className,
  type MetricScope,
  metricName,
  metricScope,
  metricValue,
  targetText,
} from "../../lib/metrics";
import type { ChallengePathStages } from "../../lib/path-content";
import { localDB, recordProgress } from "../../state/local";
import { BoardControls } from "../board/Board";
import { StagesFigure } from "../figures/StagesFigure";
import { useCountUp } from "../map/useCountUp";
import { causeText } from "../play/causes";
import { PathBuild } from "../play/PathBuild";
import { PlaySound } from "../play/PlaySound";
import { applyBoard, editCount } from "../play/path-build";
import { pathLimitName } from "../play/path-limits";
import { causeKey, limitKey, uniqueKeys } from "../play/report-keys";
import { runFeedback } from "../play/run-feedback";
import { createChallengeBoardLabels } from "./board-labels";
import { openAccountDraft } from "./draft";
import { ChallengeHistory } from "./history/ChallengeHistory";
import {
  beginBurnIn,
  type ChallengeIdentity,
  type ChallengeProgress,
  finishBurnIn,
  passStage,
} from "./progress";
import { type ChallengeMessage, QueueState } from "./QueueState";
import { QueueStateV2 } from "./QueueStateV2";
import { loadChallengeStage } from "./queue-load";
import { queueModelMatches, queuePassed } from "./queue-result";
import { DifficultyBars, StagePad } from "./StagePad";
import {
  burnInLevel,
  hashHex,
  isQueueLevel,
  runOptions,
  type StageFlowText,
  startBoard,
} from "./stage-flow";
import { useChallengeOwner } from "./useChallengeOwner";
import { useChallengeProgress } from "./useChallengeProgress";
import "./challenges.css";
import { partTitle } from "../../lib/part-text";

/** The server verifies and syncs this challenge only. Other stage flows stay on the device. */
export const ACCOUNT_CHALLENGE = "work-queue";

export interface StageFlowProps {
  /** A challenge page (`/c/<id>`) or a core boss (`/play/boss-*`). */
  kind: "challenge" | "boss";
  /** A challenge, or a boss in the challenge stage shape. */
  challenge: BuiltChallenge;
  words: StageFlowText;
  prices: Record<string, PriceTable>;
  catalog: PartSpec[];
  defaults: CatalogDefaults;
  contentVersion: string;
  simVersion: string;
  locale: Locale;
  messages: Partial<Messages>;
  artwork: { svg: string; parts: { type: string; count: number; name: string }[] };
  prerequisites: { id: string; title: string; href: string }[];
  /** The page above this one: the challenge list or the level map. */
  back: { href: string; label: string };
  /** A boss links each tested idea to the level that taught it. */
  review?: { concept: string; title: string; href: string }[];
  /** A boss links to the next core level when it is done. */
  next?: { title: string; href: string } | null;
  /** Build choices, parts and prices of the Path stages. Only Path challenges have them. */
  pathStages?: ChallengePathStages;
}
type Owner = { ownerId: string | null; held: boolean; deviceOnly: boolean; ownerReady: boolean };
type LocalBoard = Awaited<ReturnType<typeof openLocalBoard>>;
type Runtime = { local: LocalBoard; model: BoardModel; sim: SimulatorClient };

/**
 * A Path stage takes its parts and prices from its own checked Path pack; the page
 * gives them with the build choices. Other stage flows keep their props.
 */
function withPathStages(props: StageFlowProps): StageFlowProps {
  const extra = props.pathStages;
  if (!extra) return props;
  const known = new Set(props.catalog.map((part) => part.id));
  const parts = extra.parts.filter((part) => !known.has(part.id));
  return {
    ...props,
    catalog: [...props.catalog, ...parts],
    prices: { ...props.prices, ...extra.prices },
    defaults: {
      ...props.defaults,
      ...(Object.fromEntries(
        parts.map((part) => [part.id, propertyDefaults(part)]),
      ) as CatalogDefaults),
    },
  };
}

/** One stage list for every staged run: challenges and core bosses. */
export default function StageFlow(raw: StageFlowProps) {
  const props = useMemo(() => withPathStages(raw), [raw]);
  if (props.kind === "challenge" && props.challenge.spec.id === ACCOUNT_CHALLENGE)
    return <SyncedFlow {...props} />;
  return <FlowSession {...props} ownerId={null} held={false} deviceOnly={false} ownerReady />;
}

function SyncedFlow(props: StageFlowProps) {
  const { ownerId, held, deviceOnly, ready } = useChallengeOwner();
  return (
    <FlowSession
      key={`${ownerId ?? "guest"}:${held}`}
      {...props}
      ownerId={ownerId}
      held={held}
      deviceOnly={deviceOnly}
      ownerReady={ready}
    />
  );
}

function FlowSession(props: StageFlowProps & Owner) {
  const { challenge, words } = props;
  const sync = props.kind === "challenge" && challenge.spec.id === ACCOUNT_CHALLENGE;
  const t: ChallengeMessage = useCallback((key) => message(key, props.messages), [props.messages]);
  const tv: Translate = useCallback(
    (key: MessageKey, values?: MessageValues) => format(message(key, props.messages), values),
    [props.messages],
  );
  const identity = useMemo<ChallengeIdentity>(
    () => ({
      challengeId: challenge.spec.id,
      contentVersion: props.contentVersion,
      simVersion: props.simVersion,
    }),
    [challenge.spec.id, props.contentVersion, props.simVersion],
  );
  const {
    progress,
    ready,
    older,
    error,
    busy,
    syncState,
    start: startProgress,
    commit,
    restart: restartAttempt,
    restore,
    sync: syncNow,
  } = useChallengeProgress(
    identity,
    challenge,
    props.prices,
    props.defaults,
    props.ownerId,
    t,
    props.ownerReady,
    props.catalog,
  );
  const [playing, setPlaying] = useState(false);
  const [unlocked, setUnlocked] = useState(challenge.spec.prerequisites.length === 0);
  useEffect(() => {
    let active = true;
    void localDB()
      .then(async (db) => {
        const allowed = (
          await Promise.all(challenge.spec.prerequisites.map((id) => db.get("progress", id)))
        ).every((entry) => entry?.bestReport.pass);
        if (active) setUnlocked(allowed);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [challenge]);
  const start = async () => {
    if (await startProgress()) setPlaying(true);
  };
  const restart = async () => {
    if (await restartAttempt()) setPlaying(true);
  };
  const total = challenge.spec.stages.length;
  const final = progress?.stages.length === total;
  const finished = progress?.burnIn?.result;
  const current = playing && progress ? Math.min(progress.stages.length, total) : -1;
  const burnInText = words.burnIn ?? t("stage.burnInBrief");
  const hardest = Math.max(0, ...challenge.spec.stages.map((stage) => stage.level.difficulty));
  const passedCount = useCountUp(progress?.stages.length ?? 0);
  return (
    <section
      className="challenge-app"
      data-flow={props.kind}
      aria-label={props.kind === "boss" ? t("map.boss") : t("nav.challenges")}
    >
      <header className="challenge-header">
        <a href={props.back.href}>{props.back.label}</a>
        <h1>{words.title}</h1>
        {!playing && words.focus && <p className="challenge-kicker">{words.focus}</p>}
        <div className="challenge-header-meta">
          <span className="challenge-meta">
            <span>{t("challenge.difficulty")}</span>
            <DifficultyBars value={hardest} label={tv("map.difficulty", { value: hardest })} />
          </span>
          <span className="challenge-progress">
            <span className="tabular">
              {t("challenge.stages")}: {passedCount} / {total}
            </span>
            <span className="challenge-bar" aria-hidden="true">
              <span style={{ "--done": total ? passedCount / total : 0 } as CSSProperties} />
            </span>
          </span>
        </div>
      </header>
      {/* biome-ignore lint/a11y/noNoninteractiveTabindex: Keyboard users must scroll the stage list. */}
      <ol className="challenge-stages" aria-label={t("challenge.stages")} tabIndex={0}>
        {challenge.spec.stages.map((stage, index) => (
          <li
            key={stage.id}
            aria-current={current === index && !final ? "step" : undefined}
            data-passed={index < (progress?.stages.length ?? 0)}
            ref={current === index ? keepInView : undefined}
          >
            <StagePad label={String(index + 1)} passed={index < (progress?.stages.length ?? 0)} />
            <span>{words.stages[stage.id]?.title ?? stage.id}</span>
            {progress?.stages[index] && (
              <small>
                {t("challenge.passed")} · {progress.stages[index].report.stars}/3
              </small>
            )}
          </li>
        ))}
        <li
          data-final="true"
          aria-current={playing && final ? "step" : undefined}
          data-passed={finished?.report.pass ?? false}
          ref={playing && final ? keepInView : undefined}
        >
          <StagePad label={String(total + 1)} final passed={finished?.report.pass ?? false} />
          <span>{t("challenge.burnIn")}</span>
        </li>
      </ol>
      {!playing || !progress ? (
        <div className="challenge-overview">
          <div className="challenge-overview-text">
            <p className="challenge-lead">{words.brief}</p>
            <div className="challenge-final-note">
              <StagePad label="" final />
              <p>
                <strong>{t("challenge.burnIn")}</strong>
                <span>{burnInText}</span>
              </p>
            </div>
            {props.prerequisites.length > 0 && (
              <nav aria-label={t("challenge.prerequisites")}>
                <h2>{t("challenge.prerequisites")}</h2>
                <ul>
                  {props.prerequisites.map(({ id, title, href }) => (
                    <li key={id}>
                      <a href={href}>{title}</a>
                    </li>
                  ))}
                </ul>
              </nav>
            )}
            {older && <p>{t("challenge.newVersion")}</p>}
          </div>
          <button
            className="challenge-primary"
            type="button"
            ref={(button) => button?.setAttribute("autocomplete", "off")}
            disabled={!ready || busy || !!error}
            onClick={() => void start()}
          >
            {!ready
              ? t("challenge.loading")
              : progress
                ? t("challenge.continue")
                : unlocked
                  ? t("challenge.start")
                  : t("challenge.tryAnyway")}
          </button>
          <noscript>
            <p>{t("stage.needsScript")}</p>
          </noscript>
          <div className="challenge-overview-media">
            <StagesFigure
              id={challenge.spec.id}
              levels={challenge.spec.stages.map((stage) => stage.level)}
              t={tv}
              locale={props.locale}
            />
            <figure className="challenge-preview">
              <div
                // biome-ignore lint/security/noDangerouslySetInnerHtml: The build-only boardSvg writer escapes every label and attribute.
                dangerouslySetInnerHTML={{ __html: props.artwork.svg }}
              />
              <figcaption>
                {props.artwork.parts.map((part) => (
                  <span key={part.type}>
                    {part.name} <b>{part.count}</b>
                  </span>
                ))}
              </figcaption>
            </figure>
          </div>
        </div>
      ) : (
        <StageRun
          key={`${props.contentVersion}:${props.simVersion}:${progress.attemptId}:${Math.min(progress.stages.length, total)}`}
          {...props}
          progress={progress}
          commit={commit}
          restart={restart}
          restarting={busy}
          t={t}
          tv={tv}
        />
      )}
      {error && (
        <div className="challenge-error">
          <p role="alert">{error}</p>
          <button type="button" onClick={() => void restore()}>
            {t("common.retry")}
          </button>
        </div>
      )}
      {(error || finished) && (
        <div className="challenge-actions">
          <button type="button" disabled={busy} onClick={() => void restart()}>
            {t("challenge.restart")}
          </button>
        </div>
      )}
      {sync && props.ownerId && (
        <div className="challenge-account">
          <p role="status" data-challenge-sync={syncState}>
            {t(
              {
                synced: "challenge.synced",
                pending: "challenge.syncPending",
                rejected: "challenge.syncRejected",
                history: "challenge.syncHistory",
                syncing: "challenge.syncing",
              }[syncState] as Parameters<ChallengeMessage>[0],
            )}
          </p>
          <button
            type="button"
            disabled={!ready || busy || syncState === "syncing"}
            onClick={() => void syncNow(true)}
          >
            {t("challenge.sync")}
          </button>
        </div>
      )}
      {sync && props.deviceOnly && <p role="status">{t("challenge.deviceOnly")}</p>}
      {!sync && <p className="challenge-local">{t("stage.localOnly")}</p>}
      {sync && (
        <ChallengeHistory
          ownerId={props.ownerId}
          held={props.held}
          ready={props.ownerReady}
          current={{ contentVersion: props.contentVersion, simVersion: props.simVersion }}
          t={(key) => message(key, props.messages)}
          queueT={t}
        />
      )}
      {words.attribution && (
        <footer className="challenge-footer">
          <p>{words.attribution}</p>
        </footer>
      )}
    </section>
  );
}

/** Start a stage at its brief so the previous screen cannot cover the board. */
function focusStage(title: HTMLHeadingElement | null) {
  if (!title) return;
  title.focus({ preventScroll: true });
  title.scrollIntoView({ block: "start" });
}

/** The stage strip scrolls on phones; keep the current stage in view. */
function keepInView(item: HTMLLIElement | null) {
  const strip = item?.parentElement;
  if (!item || !strip || strip.scrollWidth <= strip.clientWidth) return;
  strip.scrollLeft = Math.max(0, item.offsetLeft - strip.offsetLeft - 16);
}

/** The board of a Path stage, new after each change, for its Build choices. */
function useStageBoard(model: BoardModel | undefined, on: boolean): BoardSnapshot | null {
  const cache = useRef<{ revision: number; board: BoardSnapshot } | null>(null);
  const subscribe = useCallback(
    (notify: () => void) =>
      on && model ? model.scene.revision.subscribe(() => notify()) : () => {},
    [model, on],
  );
  const read = () => {
    if (!on || !model) return null;
    const revision = model.scene.revision.peek();
    if (cache.current?.revision !== revision)
      cache.current = { revision, board: simulationSnapshot(model.doc) };
    return cache.current.board;
  };
  return useSyncExternalStore(subscribe, read, read);
}

function gauges(output: SimOutputSummary): ReadonlyMap<string, PartGauge> {
  const frame = output.finalFrame;
  if (!frame) return new Map();
  return new Map(
    output.timeline.partIds.flatMap((id, index): [string, PartGauge][] => {
      const gauge = frame.parts[index];
      return gauge ? [[id, gauge]] : [];
    }),
  );
}

function StageRun(
  props: StageFlowProps &
    Owner & {
      progress: ChallengeProgress;
      commit: (
        next: ChallengeProgress,
        previous: ChallengeProgress,
        durationMs: number,
      ) => Promise<void>;
      restart: () => Promise<void>;
      restarting: boolean;
      t: ChallengeMessage;
      tv: Translate;
    },
) {
  const { challenge, words, progress, t, tv } = props;
  const total = challenge.spec.stages.length;
  const final = progress.stages.length === total;
  const index = Math.min(progress.stages.length, total - 1);
  const stage = challenge.spec.stages[index];
  const built = stage ? challenge.stages[stage.id] : undefined;
  const text = stage ? words.stages[stage.id] : undefined;
  const queue = built ? isQueueLevel(built.spec) : false;
  const prior = progress.stages.at(-1)?.board;
  const burnInId = props.pathStages?.burnIn?.levelId;
  const level = useMemo(() => {
    if (!built) return null;
    if (!final) return built.spec;
    const burnIn = burnInLevel(built.spec, challenge.spec.burnIn);
    if (built.spec.lab?.kind !== "path") return burnIn;
    // A Path burn-in runs from its own checked Path pack, under its own level ID.
    return burnInId ? { ...burnIn, id: burnInId } : null;
  }, [built, challenge, final, burnInId]);
  // The carried board: the passed board plus the locked items that this stage adds.
  const initialBoard = useMemo(
    () => (stage ? startBoard(stage, prior) : undefined),
    [stage, prior],
  );
  const added =
    !final && stage?.carryBoard && prior && initialBoard
      ? initialBoard.parts.length +
        initialBoard.zones.length -
        prior.parts.length -
        prior.zones.length
      : 0;
  const boardLabels = useMemo(
    () => createChallengeBoardLabels(props.messages, props.locale, level),
    [props.messages, props.locale, level],
  );
  const [runtime, setRuntime] = useState<Runtime | null>(null);
  // A Path stage shows its Build choices: parts and links to keep, knobs, route order.
  const pathSource = !final && level?.lab?.kind === "path" ? level.lab.source : undefined;
  const pathStage = pathSource && level ? props.pathStages?.policies[level.id] : undefined;
  const pathBoard = useStageBoard(runtime?.model, Boolean(pathStage));
  const scope = level ? metricScope(level) : undefined;
  const [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const [reply, setReply] = useState<WorkQueueReply | null>(null);
  const [output, setOutput] = useState<SimOutputSummary | null>(null);
  const [metrics, setMetrics] = useState<ReadonlyMap<string, PartGauge>>(new Map());
  const [hint, setHint] = useState(0),
    [liveCursor, setLiveCursor] = useState(0);
  const [passed, setPassed] = useState<{
    hintTier: number;
    board: BoardSnapshot;
    output: SimOutputSummary;
    inputHash: string;
  } | null>(null);
  const beganAt = useRef(performance.now());
  const duration = () =>
    Math.min(7 * 86400 * 1000, Math.max(0, Math.floor(performance.now() - beganAt.current)));
  const epoch = useRef<number | null>(null),
    running = useRef(false),
    active = useRef(false);
  const revision = useRef(0),
    generation = useRef(0),
    captured = useRef(progress);
  captured.current = progress;
  const startup = useRef({
    level,
    built,
    stage,
    text,
    progress,
    final,
    initialBoard,
    words,
    catalog: props.catalog,
    prices: props.prices,
    defaults: props.defaults,
    challenge,
    t,
    ownerId: props.ownerId,
  });
  useEffect(() => {
    const {
      level,
      built,
      stage,
      text,
      progress,
      final,
      initialBoard,
      words,
      catalog,
      prices,
      defaults,
      challenge,
      t,
      ownerId,
    } = startup.current;
    active.current = true;
    const scope = ++generation.current;
    let dispose: (() => void) | undefined;
    if (!level || !built || !stage || !text) {
      setError(t("challenge.unavailable"));
      return;
    }
    const initial = final
      ? (progress.burnIn?.board ?? progress.stages.at(-1)?.board)
      : initialBoard;
    if (!initial) {
      setError(t("challenge.invalidProgress"));
      return;
    }
    const metadata = {
      title: words.title,
      levelId: level.id,
      stageId: stage.id,
      seed: level.seed,
    };
    // The final board must match the frozen submitted design, including after reload.
    const frozen = () => {
      const doc = createDocument(initial, metadata);
      return Promise.resolve({
        doc,
        save: async () => {},
        destroy: async () => {
          doc.destroy();
        },
      });
    };
    void (
      final
        ? frozen()
        : ownerId
          ? openAccountDraft(
              { ownerId, identity: progress, challenge, prices, defaults, catalog },
              progress,
              stage.id,
              initial,
              metadata,
            )
          : openLocalBoard(
              `challenge:${progress.contentVersion}:${progress.attemptId}:${stage.id}`,
              initial,
              metadata,
            )
    )
      .then(async (local) => {
        if (!active.current || scope !== generation.current) {
          await local.destroy();
          return;
        }
        let ownedModel: BoardModel | undefined, ownedSim: SimulatorClient | undefined;
        let unsubscribe = () => {};
        let disposed = false;
        dispose = () => {
          if (disposed) return;
          disposed = true;
          unsubscribe();
          ownedSim?.dispose();
          ownedModel?.destroy();
          void local.destroy().catch(() => {});
        };
        const model = new BoardModel(
          local.doc,
          new Map(catalog.map((part) => [part.id, part])),
          level,
          feedback,
        );
        ownedModel = model;
        const meta = roots(local.doc).meta;
        const savedHint = final || !meta.has("hintTier") ? 0 : meta.get("hintTier");
        if (
          typeof savedHint !== "number" ||
          !Number.isInteger(savedHint) ||
          savedHint < 0 ||
          savedHint > 3
        )
          throw new Error("challenge.invalidProgress");
        setHint(savedHint);
        const sim = createSimulator();
        ownedSim = sim;
        unsubscribe = model.scene.revision.subscribe(() => {
          revision.current++;
          epoch.current = null;
          setReply(null);
          setOutput(null);
          setPassed(null);
          setMetrics(new Map());
          setLiveCursor(0);
        });
        const price = prices[level.priceTable];
        if (!price) throw new Error("challenge.unavailable");
        await loadChallengeStage(sim.api, level, price, catalog);
        if (!active.current || scope !== generation.current) {
          dispose();
          return;
        }
        model.editingEnabled.value = !final;
        setRuntime({ local, model, sim });
      })
      .catch((cause) => {
        dispose?.();
        if (active.current && scope === generation.current)
          setError(
            t(
              cause instanceof Error && cause.message === "challenge.invalidProgress"
                ? "challenge.invalidProgress"
                : "challenge.unavailable",
            ),
          );
      });
    return () => {
      active.current = false;
      generation.current++;
      dispose?.();
    };
  }, []);
  // A Path run takes no par: the Path grader has its own.
  const options = () =>
    built
      ? built.spec.lab?.kind === "path"
        ? { hintTier: hint, timeline: true, visual: false }
        : runOptions(built, hint)
      : null;
  const current = (scope: number, boardRevision: number) => {
    if (!active.current || scope !== generation.current || boardRevision !== revision.current)
      throw new Error("challenge.changed");
  };
  const perform = async (work: (value: Runtime) => Promise<void>) => {
    if (!runtime || running.current) return;
    const scope = generation.current;
    running.current = true;
    setBusy(true);
    setError("");
    runtime.model.editingEnabled.value = false;
    try {
      await work(runtime);
    } catch (cause) {
      if (active.current && scope === generation.current)
        setError(
          cause instanceof Error && cause.message === "challenge.changed"
            ? t("challenge.changed")
            : t("challenge.unavailable"),
        );
    } finally {
      running.current = false;
      if (active.current && scope === generation.current) {
        setBusy(false);
        runtime.model.editingEnabled.value = !final;
      }
    }
  };
  const board = (value: Runtime) => {
    if (!final) return simulationSnapshot(value.model.doc);
    const frozen = progress.burnIn?.board ?? progress.stages.at(-1)?.board;
    if (!frozen) throw new Error("challenge.invalidProgress");
    return frozen;
  };
  // Step and Finish exist for the queue lab only. They show its event trace.
  const begin = async (value: Runtime) => {
    const scope = generation.current,
      boardRevision = revision.current;
    const settings = options();
    if (!settings) throw new Error("challenge.unavailable");
    const checked = await value.sim.api.setBoard(board(value));
    current(scope, boardRevision);
    if (!checked.valid) throw new Error("challenge.unavailable");
    const next = await value.sim.api.queueStart(settings);
    current(scope, boardRevision);
    if (!level || !queueModelMatches(next.view, level)) throw new Error("challenge.unavailable");
    epoch.current = next.epoch;
    return next;
  };
  const advance = (finish: boolean) =>
    perform(async (value) => {
      const scope = generation.current,
        boardRevision = revision.current;
      if (epoch.current === null) await begin(value);
      const session = epoch.current;
      if (session === null) throw new Error("challenge.changed");
      const next = finish
        ? await value.sim.api.queueFinish(session)
        : await value.sim.api.queueStep(session, 1);
      current(scope, boardRevision);
      setReply(next);
      setLiveCursor(next.view.result.cursor);
    });
  const scrub = (cursor: number) =>
    perform(async (value) => {
      const scope = generation.current,
        boardRevision = revision.current;
      if (epoch.current === null) return;
      const next = await value.sim.api.queueScrub(epoch.current, cursor);
      current(scope, boardRevision);
      setReply(next);
    });
  const submit = () =>
    perform(async (value) => {
      const scope = generation.current,
        boardRevision = revision.current;
      const settings = options();
      if (!settings || !level || !stage) throw new Error("challenge.unavailable");
      let previous = captured.current;
      if (final && !previous.burnIn) {
        const pending = beginBurnIn(previous, challenge);
        await props.commit(pending, previous, duration());
        previous = pending;
      }
      current(scope, boardRevision);
      const snapshot = board(value);
      const checked = await value.sim.api.setBoard(snapshot);
      if (queue && !checked.valid) throw new Error("challenge.unavailable");
      current(scope, boardRevision);
      // A normal stage runs the normal simulator; its run hash is the input hash.
      feedback("run");
      const measured = await value.sim.api.run(settings);
      current(scope, boardRevision);
      let inputHash = hashHex(measured.hash);
      let pass = measured.report.pass;
      if (queue) {
        const started = await value.sim.api.queueStart(settings);
        current(scope, boardRevision);
        const next = await value.sim.api.queueFinish(started.epoch);
        current(scope, boardRevision);
        if (!queueModelMatches(next.view, level) || (pass && !queuePassed(next.view)))
          throw new Error("challenge.unavailable");
        epoch.current = next.epoch;
        setReply(next);
        setLiveCursor(next.view.result.cursor);
        inputHash = next.view.inputHash;
        pass &&= queuePassed(next.view);
      }
      runFeedback(measured);
      setOutput(measured);
      setMetrics(gauges(measured));
      await value.local.save();
      current(scope, boardRevision);
      if (final) {
        if (!previous.burnIn?.result)
          await props.commit(
            finishBurnIn(previous, challenge, measured.report, inputHash),
            previous,
            duration(),
          );
        return;
      }
      if (!pass) return;
      setPassed({ hintTier: hint, board: snapshot, output: measured, inputHash });
      // The boss counts on the core path when its last stage passes.
      if (props.kind === "boss" && index === total - 1)
        await recordProgress(challenge.spec.id, measured.report, inputHash).catch(() => {});
    });
  const nextStage = () =>
    perform(async () => {
      if (!passed || !stage) return;
      const previous = captured.current;
      await props.commit(
        passStage(previous, challenge, {
          stageId: stage.id,
          hintTier: passed.hintTier,
          board: passed.board,
          report: passed.output.report,
          inputHash: passed.inputHash,
        }),
        previous,
        duration(),
      );
    });
  const reset = () =>
    perform(async (value) => {
      if (!level || final || !initialBoard) return;
      const doc = createDocument(initialBoard, { levelId: level.id, seed: level.seed });
      value.model.editingEnabled.value = true;
      try {
        value.model.importFile(exportDocument(doc));
        roots(value.model.doc).meta.set("hintTier", hint);
      } finally {
        value.model.editingEnabled.value = false;
        doc.destroy();
      }
      await value.local.save();
    });
  const showHint = () =>
    perform(async (value) => {
      const scope = generation.current;
      const tier = Math.min(3, hint + 1);
      roots(value.model.doc).meta.set("hintTier", tier);
      setPassed(null);
      setOutput(null);
      setReply(null);
      setMetrics(new Map());
      setLiveCursor(0);
      epoch.current = null;
      const boardRevision = revision.current;
      await value.local.save();
      current(scope, boardRevision);
      setHint(tier);
    });
  if (!stage || !level || !built || !text) return <p role="alert">{t("challenge.unavailable")}</p>;
  const recorded = progress.burnIn?.result;
  /** Path choices name parts by their kind, with a number when two share it. */
  const choiceLabel = (id: string) => {
    const node = runtime?.model.scene.nodes.get(id);
    if (node?.label) return node.label;
    const given = built.spec.given;
    const row =
      given.parts.find((part) => part.id === id) ?? given.zones.find((zone) => zone.id === id);
    const type = node?.type ?? row?.type;
    if (!type) return id;
    const same = [...given.parts, ...given.zones].filter((item) => item.type === type);
    const at = same.findIndex((item) => item.id === id);
    const name = boardLabels.labels.partTitle(type, id) || partTitle(t, type);
    return same.length > 1 && at >= 0 ? tv("play.path.partNumber", { name, n: at + 1 }) : name;
  };
  const partLabel = (id: string | null) => {
    const part = runtime
      ? simulationSnapshot(runtime.model.doc).parts.find((item) => item.id === id)
      : undefined;
    return part ? boardLabels.labels.partTitle(part.type, part.id) : (id ?? "");
  };
  return (
    <div className="challenge-stage" data-stage={final ? "burn-in" : stage.id}>
      <div className="challenge-brief">
        <h2 ref={focusStage} tabIndex={-1}>
          {final ? t("challenge.burnIn") : text.title}
        </h2>
        {!final && <p className="stage-count">{tv("stage.of", { number: index + 1, total })}</p>}
        <p>{final ? (words.burnIn ?? t("stage.burnInBrief")) : text.brief}</p>
        {!final && index > 0 && stage.carryBoard && (
          <p className="stage-carried" data-added={added}>
            {tv("stage.carried", { number: index })}
            {added > 0 && ` ${tv("stage.carriedAdded", { count: added })}`}
          </p>
        )}
        {!final && (
          <button
            className="challenge-hint"
            type="button"
            disabled={!runtime || busy || hint === 3}
            onClick={() => void showHint()}
          >
            <Icon name="hint" />
            {t("play.hint")}
          </button>
        )}
        {hint > 0 && <p className="challenge-hint-text">{text.hints[hint - 1]}</p>}
        {recorded && queue && (
          <p>
            {t("challenge.finalSaved")}{" "}
            {recorded.report.pass ? t("challenge.complete") : t("challenge.failed")}
          </p>
        )}
      </div>
      <div className="challenge-board">
        {runtime ? (
          <BoardControls
            {...boardLabels}
            toolbar={<PlaySound />}
            model={runtime.model}
            save={runtime.local.save}
            title={words.title}
            allowedParts={level.limits.allowedParts}
            fixedTopology={level.type === "tune" || level.lab?.kind === "path"}
            // The stage owns the one filled button (Test design or Next stage).
            primaryActions={false}
            span={level.span}
            metrics={metrics}
          />
        ) : (
          <p role="status">{t("challenge.loading")}</p>
        )}
      </div>
      {pathSource && pathStage && pathBoard && runtime && props.prices[level.priceTable] && (
        <section className="path-panel stage-path" aria-label={tv("play.path.choices")}>
          <PathBuild
            board={pathBoard}
            given={built.spec.given}
            policy={pathStage.build ?? {}}
            source={pathSource}
            catalog={props.catalog}
            prices={props.prices[level.priceTable] as PriceTable}
            names={text.options}
            partLabel={choiceLabel}
            edits={
              level.type === "fix" && level.limits.maxEdits !== null
                ? { count: editCount(built.spec.given, pathBoard), max: level.limits.maxEdits }
                : null
            }
            disabled={busy}
            t={tv}
            change={(next) => {
              try {
                applyBoard(runtime.model, next, built.spec.given);
                void runtime.local.save();
              } catch {
                setError(t("challenge.unavailable"));
              }
            }}
          />
        </section>
      )}
      <div className="challenge-actions">
        {!final && (
          <button type="button" disabled={!runtime || busy} onClick={() => void reset()}>
            {t("play.reset")}
          </button>
        )}
        {!final && queue && (
          <>
            <button type="button" disabled={!runtime || busy} onClick={() => void advance(false)}>
              {t("challenge.step")}
            </button>
            <button type="button" disabled={!runtime || busy} onClick={() => void advance(true)}>
              {t("challenge.finish")}
            </button>
          </>
        )}
        {(!recorded || queue) && (
          <button
            type="button"
            className={passed ? undefined : "challenge-primary"}
            disabled={!runtime || busy}
            onClick={() => void submit()}
          >
            {recorded
              ? t("challenge.replay")
              : final
                ? t("challenge.burnIn")
                : t("challenge.submit")}
          </button>
        )}
        {passed && (
          <button
            type="button"
            className="challenge-primary"
            disabled={busy}
            onClick={() => void nextStage()}
          >
            {t("challenge.nextStage")}
          </button>
        )}
        {output && (
          <output data-pass={output.report.pass}>
            <Icon name={output.report.pass ? "pass" : "fail"} />
            {output.report.pass ? t("challenge.passed") : t("challenge.failed")} ·{" "}
            {output.report.stars}/3
          </output>
        )}
      </div>
      {error && (
        <div className="challenge-error">
          <p role="alert">{error}</p>
          <button type="button" onClick={() => location.reload()}>
            {t("common.retry")}
          </button>
          <button type="button" disabled={props.restarting} onClick={() => void props.restart()}>
            {t("challenge.restart")}
          </button>
        </div>
      )}
      {output && queue && <p className="challenge-explanation">{text.explanation}</p>}
      {output && !queue && (
        <StageResult
          output={output}
          disconnected={
            !final &&
            !pathSource &&
            !!runtime &&
            !output.report.pass &&
            runtime.model.scene.links.size === 0
          }
          explanation={final ? null : text.explanation}
          concept={final ? null : text.concept_card}
          review={
            output.report.pass
              ? []
              : (props.review ?? []).filter((item) => level.concepts.includes(item.concept))
          }
          partLabel={partLabel}
          messages={props.messages}
          scope={scope}
          t={t}
          tv={tv}
        />
      )}
      {reply && (
        <>
          <label className="challenge-cursor">
            {t("challenge.replay")}
            <input
              type="range"
              min={0}
              max={liveCursor}
              value={reply.view.result.cursor}
              disabled={busy}
              onChange={(event) => void scrub(Number(event.target.value))}
            />
          </label>
          {reply.view.result.modelVersion === "work-queue/2" ? (
            <QueueStateV2
              result={reply.view.result}
              connections={
                runtime
                  ? simulationSnapshot(runtime.model.doc).connections
                  : level.given.connections
              }
              jobs={level.lab?.kind === "workQueue" ? level.lab.source.jobs : []}
              t={t}
              onScrub={(cursor) => void scrub(cursor)}
              busy={busy}
            />
          ) : (
            <QueueState
              result={reply.view.result}
              t={t}
              onScrub={(cursor) => void scrub(cursor)}
              busy={busy}
            />
          )}
        </>
      )}
      {recorded && !queue && (
        <section className="stage-final" aria-labelledby="stage-final-title">
          <h2 id="stage-final-title">{t("stage.finalReport")}</h2>
          <ol>
            {progress.stages.map((pass) => (
              <li key={pass.stageId}>
                <span>{words.stages[pass.stageId]?.title ?? pass.stageId}</span>
                <span className="tabular">{tv("report.stars", { stars: pass.report.stars })}</span>
              </li>
            ))}
          </ol>
          <p data-pass={recorded.report.pass}>
            <Icon name={recorded.report.pass ? "pass" : "fail"} />
            {recorded.report.pass ? t("stage.burnInPassed") : t("stage.burnInFailed")}
          </p>
          {props.kind === "boss" && <p>{t("boss.complete")}</p>}
          {props.kind === "boss" && props.next && (
            <a className="challenge-primary" href={props.next.href}>
              {t("play.next")}: {props.next.title}
            </a>
          )}
        </section>
      )}
    </div>
  );
}

/** The result of one normal stage run: verdict, targets, limits, causes and the lesson. */
function StageResult(props: {
  disconnected: boolean;
  output: SimOutputSummary;
  explanation: string | null;
  concept: string | null;
  review: { concept: string; title: string; href: string }[];
  partLabel: (id: string | null) => string;
  messages: Partial<Messages>;
  /** "path" for a Path stage: some metrics use other units. */
  scope?: MetricScope | undefined;
  t: ChallengeMessage;
  tv: Translate;
}) {
  const { output, t, tv, messages, scope } = props;
  const report = output.report;
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    heading.current?.focus();
  }, []);
  const limitText = () => t("report.limit.general");
  const causes = [...output.postmortem].sort((a, b) => a.tick - b.tick).slice(0, 3);
  // An empty route can meet a latency target without serving a single request.
  const targets = props.disconnected
    ? report.targets.filter((target) => !target.pass)
    : report.targets;
  return (
    <section
      className="stage-result"
      data-pass={report.pass ? "true" : "false"}
      aria-labelledby="stage-result-title"
    >
      <h3 id="stage-result-title" ref={heading} tabIndex={-1}>
        <Icon name={report.pass ? "pass" : "fail"} />
        {report.pass ? t("report.passed") : t("report.failed")} ·{" "}
        {tv("report.stars", { stars: report.stars })}
      </h3>
      {props.disconnected ? (
        <p>{tv("play.fix.disconnected")}</p>
      ) : (
        <p className="tabular">
          {tv("report.summary", {
            p99: metricValue("p99", report.p99Ms),
            cost: metricValue("cost", report.costUsdMonth),
          })}
        </p>
      )}
      <ul className="stage-targets">
        {targets.map((target) => (
          <li
            key={`${target.metric}:${target.class}:${target.min}:${target.max}`}
            data-pass={target.pass ? "true" : "false"}
          >
            <Icon name={target.pass ? "pass" : "fail"} />
            <span>
              {metricName(target.metric, messages)}
              {target.class && target.class !== "*" && <small> · {className(target.class)}</small>}
            </span>
            <span className="tabular">{metricValue(target.metric, target.measured, scope)}</span>
            <span>{targetText(target, messages, scope)}</span>
          </li>
        ))}
        {report.limits
          .filter((limit) => !limit.pass)
          .map((limit, index, all) => (
            <li key={uniqueKeys(all, limitKey)[index]} data-pass="false">
              <Icon name="fail" />
              <span>
                {limit.textKey === "sim.limit.eventTargets"
                  ? tv("sim.limit.eventTargets", {
                      ids: limit.partIds.map((id) => props.partLabel(id)).join(", "),
                    })
                  : (pathLimitName(limit.textKey, tv) ??
                    t(`report.limit.${limit.kind}` as MessageKey))}
              </span>
              <span className="tabular">
                {limit.measured === null
                  ? ""
                  : limit.kind === "budget"
                    ? metricValue("cost", limit.measured)
                    : String(limit.measured)}
              </span>
              <span>
                {limit.maximum === null
                  ? ""
                  : limit.kind === "budget"
                    ? tv("report.under", { value: metricValue("cost", limit.maximum) })
                    : tv("report.atMost", { count: limit.maximum })}
              </span>
            </li>
          ))}
      </ul>
      {!report.pass && causes.length > 0 && (
        <>
          <h4>{t("report.brokeFirst")}</h4>
          <ol className="stage-causes">
            {causes.map((step, index) => (
              <li key={uniqueKeys(causes, causeKey)[index]}>
                {causeText(
                  tv,
                  step,
                  props.partLabel(step.partId ?? step.connectionId),
                  limitText,
                  (metric) => {
                    const target = report.targets.find(
                      (item) => item.metric === metric && !item.pass,
                    );
                    return target ? targetText(target, messages, scope) : null;
                  },
                )}
              </li>
            ))}
          </ol>
        </>
      )}
      {props.review.length > 0 && (
        <nav aria-label={t("stage.review")}>
          <p>{t("stage.review")}</p>
          <ul>
            {props.review.map((item) => (
              <li key={item.concept}>
                <a href={item.href}>{item.title}</a>
              </li>
            ))}
          </ul>
        </nav>
      )}
      {props.explanation && <p className="challenge-explanation">{props.explanation}</p>}
      {props.concept && <p className="stage-concept">{props.concept}</p>}
    </section>
  );
}
