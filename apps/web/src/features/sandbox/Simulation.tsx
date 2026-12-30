import { type BoardModel, frameBounds, roots, simulationSnapshot } from "@cogore/board";
import type { BoardSnapshot, PartGauge, PriceTable } from "@cogore/schema";
import { createSimulator, type SimOutputSummary, type SimulatorClient } from "@cogore/sim";
import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { feedback } from "../../lib/feedback";
import { type MessageKey, type Translate, useMessages } from "../../lib/i18n";
import { className, clock, metricName, metricValue, targetText } from "../../lib/metrics";
import { partTitle } from "../../lib/part-text";
import { occludedBottom, occludedRight } from "../board/Board";
import { frameMetrics } from "../play/frames";
import { listenToRun, runFeedback } from "../play/run-feedback";
import { parseSettings, sandboxLevel, savedSettings } from "./settings";
import { SandboxSettingsPanel } from "./TrafficSettings";

/** Limit rows by their simulator text key. The words live in `sandbox.limit.*`. */
const limitKeys: Record<string, MessageKey> = {
  "sim.board.limits": "sandbox.limit.boardLimits",
  "sim.board.invalid": "sandbox.limit.boardInvalid",
  "sim.limit.allowed": "sandbox.limit.allowed",
  "sim.limit.banned": "sandbox.limit.banned",
  "sim.limit.budget": "sandbox.limit.budget",
  "sim.limit.parts": "sandbox.limit.parts",
  "sim.limit.edits": "sandbox.limit.edits",
  "sim.limit.hosts": "sandbox.limit.hosts",
  "sim.limit.hostCpu": "sandbox.limit.hostCpu",
  "sim.limit.hostRam": "sandbox.limit.hostRam",
  "sim.limit.hostDisk": "sandbox.limit.hostDisk",
  "sim.limit.hostPrice": "sandbox.limit.hostPrice",
  "sim.limit.locked": "sandbox.limit.locked",
  "sim.limit.fixedMeasurement": "sandbox.limit.fixedMeasurement",
  "sim.limit.fixedConnection": "sandbox.limit.fixedConnection",
  "sim.limit.regions": "sandbox.limit.regions",
  "sim.limit.managed": "sandbox.limit.managed",
  "sim.limit.retention": "sandbox.limit.retention",
  "sim.limit.edgePopulation": "sandbox.limit.edgePopulation",
  "sim.limit.storageWorkload": "sandbox.limit.storageWorkload",
  "sim.limit.subscriberWorkload": "sandbox.limit.subscriberWorkload",
  "sim.limit.tuneTopology": "sandbox.limit.tuneTopology",
  "sim.limit.acceptedJobs": "sandbox.limit.acceptedJobs",
  "sim.limit.deliveryComplete": "sandbox.limit.deliveryComplete",
  "sim.limit.disconnected": "sandbox.limit.disconnected",
  "sim.limit.logRetention": "sandbox.limit.logRetention",
  "sim.limit.noEarlyDelivery": "sandbox.limit.noEarlyDelivery",
  "sim.limit.replayComplete": "sandbox.limit.replayComplete",
  "sim.limit.restoreComplete": "sandbox.limit.restoreComplete",
};

/** Test time: m:ss from one minute, else seconds with as many digits as one step needs. */
function testTime(value: number, step: number) {
  if (value >= 60) return clock(value);
  const digits = step >= 1 ? 0 : step >= 0.1 ? 1 : step >= 0.01 ? 2 : 3;
  return `${value.toLocaleString("en", { minimumFractionDigits: digits, maximumFractionDigits: digits })} s`;
}
const count = (value: number) => value.toLocaleString("en", { maximumFractionDigits: 2 });

export function SandboxSimulation({
  model,
  prices,
  locked,
  onLocked,
  emphasis = true,
  barStart,
  onPanel,
  children,
}: {
  model: BoardModel;
  prices: PriceTable;
  locked: boolean;
  onLocked: (value: boolean) => void;
  /** False while another action on screen is the one filled button. */
  emphasis?: boolean;
  /** Page actions at the start of the bar (Add part). They can close the test panels. */
  barStart?: (closePanels: () => void) => ReactNode;
  /** Tells the page when test settings or results open, so it closes its own sheet. */
  onPanel?: (open: boolean) => void;
  children: (
    metrics: ReadonlyMap<string, PartGauge>,
    sim: SimulatorClient | null,
    running: boolean,
    speed: number,
  ) => ReactNode;
}) {
  const { t } = useMessages();
  const [sim, setSim] = useState<SimulatorClient | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false),
    [reportOpen, setReportOpen] = useState(false);
  const [compactPanel, setCompactPanel] = useState(false);
  const shell = useRef<HTMLDivElement>(null);
  const [busy, setBusy] = useState(false),
    [running, setRunning] = useState(false),
    [error, setError] = useState("");
  const [status, setStatus] = useState(""),
    [tick, setTick] = useState(0),
    [speed, setSpeed] = useState(1);
  const [output, setOutput] = useState<SimOutputSummary | null>(null);
  const [metrics, setMetrics] = useState<ReadonlyMap<string, PartGauge>>(new Map());
  const current = useRef<BoardSnapshot>(simulationSnapshot(model.doc));
  const seconds = useRef(0.1),
    totalTicks = useRef(600),
    prepared = useRef(false),
    heat = useRef<ReturnType<typeof listenToRun> | null>(null),
    pending = useRef(false),
    generation = useRef(0);
  const settingsButton = useRef<HTMLButtonElement>(null);
  const resultsButton = useRef<HTMLButtonElement>(null);
  const mounted = useRef(false);
  const panelOpen = settingsOpen || reportOpen;
  useEffect(() => onPanel?.(panelOpen), [onPanel, panelOpen]);
  useEffect(() => {
    const element = shell.current;
    const transport = element?.querySelector(".sandbox-transport");
    if (!element || !transport) return;
    let frame = 0;
    const measure = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() =>
        element.style.setProperty("--transport-height", `${transport.clientHeight}px`),
      );
    };
    const observer = new ResizeObserver(measure);
    observer.observe(transport);
    measure();
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  }, []);
  useEffect(() => {
    const element = shell.current;
    const surface = element?.querySelector<HTMLElement>(".board-surface");
    const panel = element?.querySelector<HTMLElement>(":scope > .sandbox-panel");
    if (!panelOpen || !element || !surface || !panel) return;
    const previous = model.camera.peek();
    // Keep the board in the part of the screen that the panel leaves free. On phones the
    // panel is a sheet over the bottom of the board; wide screens keep it on the right.
    let frame = 0;
    // The next frame applies the size, so the observer never loops in one frame.
    const fit = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        element.style.setProperty("--panel-height", `${panel.offsetHeight}px`);
        model.camera.value = frameBounds(
          model.scene.bounds(),
          surface.clientWidth - occludedRight(surface),
          surface.clientHeight - occludedBottom(surface),
          surface.clientWidth < 640 ? 24 : 48,
        );
      });
    };
    const observer = new ResizeObserver(fit);
    observer.observe(surface);
    observer.observe(panel);
    fit();
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      element.style.removeProperty("--panel-height");
      model.camera.value = previous;
    };
  }, [model, panelOpen]);
  useEffect(() => {
    mounted.current = true;
    const worker = createSimulator();
    setSim(worker);
    return () => {
      mounted.current = false;
      worker.dispose();
    };
  }, []);
  useEffect(() => {
    onLocked(busy || running);
    return () => onLocked(false);
  }, [busy, running, onLocked]);
  const reset = useCallback(() => {
    generation.current++;
    prepared.current = false;
    void sim?.api.pause().catch(() => {});
    setRunning(false);
    setTick(0);
    setOutput(null);
    setReportOpen(false);
    setMetrics(new Map());
    setStatus("");
  }, [sim]);
  useEffect(() => {
    const remove = model.scene.revision.subscribe(reset);
    const changed = (event: { keysChanged: Set<string> }) => {
      if (event.keysChanged.has("sandbox")) reset();
    };
    roots(model.doc).meta.observe(changed);
    return () => {
      remove();
      roots(model.doc).meta.unobserve(changed);
    };
  }, [model, reset]);
  useEffect(
    () =>
      sim?.onMessage((event) => {
        if (!prepared.current) return;
        if (event.type === "frame") {
          setTick(event.tick + 1);
          const gauges = frameMetrics(
            event,
            current.current.parts.map((part) => part.id),
          );
          if (prepared.current) heat.current?.(gauges.values());
          setMetrics(gauges);
        } else if (event.type === "paused") {
          setTick(event.tick);
          setRunning(false);
        } else if (event.type === "complete") {
          setRunning(false);
          setOutput(event.output);
          setTick(event.output.report.ticksCompleted);
          setStatus(t("sandbox.testDoneOpen"));
        } else if (event.type === "error") {
          setRunning(false);
          prepared.current = false;
          setError(t("sandbox.testStopped"));
        }
      }),
    [sim, t],
  );
  useEffect(() => {
    if (locked) {
      void sim?.api.pause().catch(() => {});
      setRunning(false);
    }
  }, [locked, sim]);
  const execute = async (action: (generation: number) => Promise<void>) => {
    if (!sim || pending.current || locked) return;
    pending.current = true;
    setBusy(true);
    setError("");
    const id = generation.current;
    try {
      await action(id);
    } catch (cause) {
      if (mounted.current) {
        setRunning(false);
        prepared.current = false;
        setError(
          cause instanceof Error
            ? cause.message
            : typeof cause === "string"
              ? cause
              : t("sandbox.testFailed"),
        );
      }
    } finally {
      if (id !== generation.current) {
        prepared.current = false;
        void sim.api.pause().catch(() => {});
      }
      pending.current = false;
      if (mounted.current) setBusy(false);
    }
  };
  const prepare = async () => {
    if (!sim || prepared.current) return;
    const settings = parseSettings(savedSettings(model), model);
    current.current = simulationSnapshot(model.doc);
    seconds.current = settings.time.tickSeconds;
    totalTicks.current = settings.time.ticks;
    const level = sandboxLevel(settings, current.current);
    await sim.api.load(level, prices, current.current.catalogVersion);
    await sim.api.setBoard(current.current);
    heat.current = listenToRun();
    prepared.current = true;
  };
  const options = { sandbox: true, timeline: true, visual: false };
  const valid = (id: number) => mounted.current && id === generation.current;
  const showFrame = (frame: { parts: PartGauge[] }, ids: string[]) =>
    setMetrics(
      new Map(ids.flatMap((id, i) => (frame.parts[i] ? [[id, frame.parts[i]] as const] : []))),
    );
  const run = () =>
    execute(async (id) => {
      if (!sim) return;
      feedback("run");
      await sim.api.pause();
      setRunning(false);
      prepared.current = false;
      await prepare();
      const result = await sim.api.run(options);
      if (!valid(id)) return;
      runFeedback(result);
      setOutput(result);
      setReportOpen(true);
      setSettingsOpen(false);
      setTick(result.report.ticksCompleted);
      const last = result.finalFrame;
      if (last) showFrame(last, result.timeline.partIds);
      setStatus(t("sandbox.testDone"));
    });
  const closeSettings = () => {
    setSettingsOpen(false);
    settingsButton.current?.focus();
  };
  const closeResults = () => {
    setReportOpen(false);
    resultsButton.current?.focus();
  };
  const step = seconds.current;
  const time = (ticks: number) => testTime(ticks * step, step);
  const partLabel = (id: string) => {
    const node = model.scene.nodes.get(id);
    return node ? node.label || partTitle(t, node.type) : t("sandbox.removedPart");
  };
  const linkLabel = (id: string) => {
    const link = model.scene.links.get(id);
    return link
      ? t("sandbox.connectionOf", { from: partLabel(link.from.node), to: partLabel(link.to.node) })
      : t("sandbox.aConnection");
  };
  const sizeControl = (
    <button
      type="button"
      className="btn btn-text sandbox-panel-size"
      aria-expanded={!compactPanel}
      onClick={() => setCompactPanel(!compactPanel)}
    >
      {compactPanel ? t("sandbox.largerPanel") : t("sandbox.smallerPanel")}
    </button>
  );
  const live = () =>
    void execute(async (id) => {
      if (!sim) return;
      if (running) {
        await sim.api.pause();
        setRunning(false);
        setStatus(t("sandbox.paused"));
      } else {
        if (output) {
          prepared.current = false;
          setOutput(null);
          setReportOpen(false);
        }
        await prepare();
        if (!valid(id)) return;
        feedback("run");
        await sim.api.start({ ...options, speed });
        setRunning(true);
        setStatus(t("sandbox.liveRunning"));
      }
    });
  return (
    <div
      ref={shell}
      className="sandbox-simulation"
      data-panel-open={panelOpen}
      data-panel-compact={compactPanel}
      data-running={running || undefined}
    >
      {/* After an edit no test owns the board, so its old traffic marks clear. */}
      {children(metrics, tick === 0 && !running ? null : sim, running, speed)}
      <section className="sandbox-transport" aria-label={t("sandbox.controls")}>
        <p className="sandbox-run-status" role={error ? "alert" : "status"}>
          {error || status}
        </p>
        <div className="sandbox-bar">
          {barStart?.(() => {
            setSettingsOpen(false);
            setReportOpen(false);
          })}
          <button
            type="button"
            className="btn btn-text sandbox-bar-settings"
            ref={settingsButton}
            disabled={busy || running}
            aria-expanded={settingsOpen}
            onClick={() => {
              setSettingsOpen(!settingsOpen);
              setReportOpen(false);
            }}
          >
            <Icon name="tune" />
            {t("sandbox.testSettings")}
          </button>
          {output && (
            <button
              type="button"
              ref={resultsButton}
              className="btn btn-text sandbox-bar-results"
              aria-expanded={reportOpen}
              onClick={() => {
                setReportOpen(!reportOpen);
                setSettingsOpen(false);
              }}
            >
              <Icon name="list" />
              {t("sandbox.results")}
            </button>
          )}
          <span className="sandbox-bar-gap" aria-hidden="true" />
          <button
            type="button"
            className="btn btn-text sandbox-live"
            disabled={!sim || busy || locked}
            onClick={live}
          >
            <Icon name={running ? "pause" : "run"} />
            {running ? t("sandbox.pause") : t("sandbox.watchLive")}
          </button>
          {running && (
            <label className="sandbox-speed">
              <span className="sr-only">{t("sandbox.speed")}</span>
              <select
                value={speed}
                disabled={busy}
                onChange={(e) => {
                  const value = Number(e.target.value);
                  setSpeed(value);
                  void sim?.api.setSpeed(value);
                }}
              >
                {[0.25, 0.5, 1, 2, 4, 8, 16].map((value) => (
                  <option key={value} value={value}>
                    {value}×
                  </option>
                ))}
              </select>
            </label>
          )}
          <output
            className="sandbox-clock"
            aria-label={t("sandbox.time")}
            aria-live="off"
            hidden={!running && tick === 0}
            data-running={running || undefined}
          >
            {time(tick)}
            <span> {t("sandbox.timeOf", { total: time(totalTicks.current) })}</span>
          </output>
          <button
            type="button"
            className={`${emphasis && !settingsOpen ? "btn btn-primary" : "btn btn-text"} sandbox-run`}
            disabled={!sim || busy || locked}
            onClick={() => void run()}
          >
            {busy ? t("sandbox.testing") : t("sandbox.runTest")}
          </button>
        </div>
      </section>
      {settingsOpen && (
        <SandboxSettingsPanel
          model={model}
          sizeControl={sizeControl}
          disabled={locked || busy || running || model.readOnly.peek()}
          close={closeSettings}
          applied={() => {
            setError("");
            setStatus(t("sandbox.settingsSaved"));
            closeSettings();
          }}
        />
      )}
      {reportOpen && output && (
        <Results
          output={output}
          model={model}
          t={t}
          tick={tick}
          time={time}
          partLabel={partLabel}
          linkLabel={linkLabel}
          sizeControl={sizeControl}
          close={closeResults}
          scrub={(index, select) =>
            void execute(async (id) => {
              const frame = await sim?.api.scrubTo(index);
              if (frame && valid(id)) {
                setTick(index + 1);
                showFrame(frame, output.timeline.partIds);
                if (select) model.select([select]);
              }
            })
          }
        />
      )}
    </div>
  );
}

/** The test results: summary, traffic, targets and limits, first failures, invoice. */
function Results({
  output,
  model,
  t,
  tick,
  time,
  partLabel,
  linkLabel,
  sizeControl,
  close,
  scrub,
}: {
  output: SimOutputSummary;
  model: BoardModel;
  t: Translate;
  tick: number;
  time: (ticks: number) => string;
  partLabel: (id: string) => string;
  linkLabel: (id: string) => string;
  sizeControl: ReactNode;
  close: () => void;
  scrub: (index: number, select?: string) => void;
}) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus(), []);
  return (
    <section
      className="sandbox-panel sandbox-results"
      aria-label={t("sandbox.resultsLabel")}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.stopPropagation();
        close();
      }}
    >
      <div className="sandbox-panel-heading">
        <h2 ref={heading} tabIndex={-1} data-pass={output.report.pass}>
          <Icon name={output.report.pass ? "pass" : "fail"} />
          {output.report.pass ? t("sandbox.passed") : t("sandbox.failed")}
        </h2>
        <div className="sandbox-panel-controls">
          {sizeControl}
          <button
            type="button"
            className="btn btn-text sandbox-close"
            aria-label={t("sandbox.closeResults")}
            onClick={close}
          >
            <Icon name="close" />
          </button>
        </div>
      </div>
      <dl className="sandbox-summary">
        <div>
          <dt>{metricName("cost")}</dt>
          <dd>{metricValue("cost", output.report.costUsdMonth)}</dd>
        </div>
        <div>
          <dt>{metricName("p99")}</dt>
          <dd>{metricValue("p99", output.report.p99Ms)}</dd>
        </div>
        <div>
          <dt>{t("sandbox.trafficTested")}</dt>
          <dd>{time(output.report.ticksCompleted)}</dd>
        </div>
      </dl>
      <p>{t("sandbox.noStars")}</p>
      {output.timeline.completedTicks > 0 && (
        <label>
          {t("sandbox.replay")}
          <input
            type="range"
            min={0}
            max={output.report.ticksCompleted - 1}
            step={1}
            value={Math.max(0, tick - 1)}
            onChange={(e) => scrub(Number(e.target.value))}
          />
          <output aria-label={t("sandbox.replayValue")} aria-live="off">
            {time(tick)}
          </output>
          <small>{t("sandbox.replayHelp")}</small>
        </label>
      )}
      <div className="sandbox-table">
        <table>
          <caption>{t("sandbox.trafficResults")}</caption>
          <thead>
            <tr>
              <th scope="col">{t("sandbox.traffic")}</th>
              <th scope="col">{t("sandbox.requests")}</th>
              <th scope="col">{t("sandbox.errors")}</th>
              <th scope="col">{metricName("p99")}</th>
            </tr>
          </thead>
          <tbody>
            {output.report.classes.map((item) => (
              <tr key={item.id}>
                <th scope="row">{className(item.id)}</th>
                <td>{count(item.requests)}</td>
                <td>{metricValue("errorRate", item.errorRate)}</td>
                <td>{metricValue("p99", item.p99Ms)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="sandbox-table">
        <table>
          <caption>{t("sandbox.targetsLimits")}</caption>
          <thead>
            <tr>
              <th scope="col">{t("sandbox.check")}</th>
              <th scope="col">{t("sandbox.measured")}</th>
              <th scope="col">{t("sandbox.result")}</th>
            </tr>
          </thead>
          <tbody>
            {output.report.targets.map((target) => (
              <tr key={`${target.metric}:${target.class}:${target.min}:${target.max}`}>
                <th scope="row">
                  {metricName(target.metric)}
                  {target.class && (
                    <small>
                      {target.class === "*" ? t("sandbox.eachClass") : className(target.class)}
                    </small>
                  )}
                  <small>{targetText(target)}</small>
                </th>
                <td>{metricValue(target.metric, target.measured)}</td>
                <td data-pass={target.pass}>
                  <Icon name={target.pass ? "pass" : "fail"} />
                  {target.pass ? t("sandbox.pass") : t("sandbox.fail")}
                </td>
              </tr>
            ))}
            {output.report.limits
              .toSorted((a, b) => Number(a.pass) - Number(b.pass))
              .map((limit) => (
                <tr key={`${limit.textKey}:${limit.partIds.join(":")}`}>
                  <th scope="row">
                    {limitKeys[limit.textKey]
                      ? t(limitKeys[limit.textKey] as MessageKey)
                      : metricName(limit.kind)}
                    {limit.partIds.length > 0 && (
                      <small>{limit.partIds.map(partLabel).join(", ")}</small>
                    )}
                  </th>
                  <td>
                    {limit.measured === null ? t("sandbox.checked") : count(limit.measured)}
                    {limit.maximum !== null
                      ? t("sandbox.limitOf", { limit: count(limit.maximum) })
                      : ""}
                  </td>
                  <td data-pass={limit.pass}>
                    <Icon name={limit.pass ? "pass" : "fail"} />
                    {limit.pass ? t("sandbox.pass") : t("sandbox.fail")}
                  </td>
                </tr>
              ))}
          </tbody>
        </table>
      </div>
      {output.postmortem.length > 0 && (
        <>
          <h3>{t("sandbox.firstFailures")}</h3>
          <ul>
            {output.postmortem.map((cause) => (
              <li key={`${cause.tick}:${cause.partId}:${cause.connectionId}:${cause.metric}`}>
                <button
                  type="button"
                  className="btn btn-text"
                  onClick={() => scrub(cause.tick, cause.partId ?? undefined)}
                >
                  {time(cause.tick + 1)}:{" "}
                  {cause.partId
                    ? partLabel(cause.partId)
                    : cause.connectionId
                      ? linkLabel(cause.connectionId)
                      : t("sandbox.system")}
                  , {metricName(cause.metric)} {metricValue(cause.metric, cause.value)}
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
      <details>
        <summary>{t("sandbox.invoice")}</summary>
        <div className="sandbox-table">
          <table>
            <thead>
              <tr>
                <th scope="col">{t("sandbox.item")}</th>
                <th scope="col">{metricName("cost")}</th>
              </tr>
            </thead>
            <tbody>
              {output.report.invoice.map((line) => (
                <tr key={`${line.item}:${line.partId}`}>
                  <th scope="row">
                    {(line.partId && model.scene.nodes.get(line.partId)?.label) ||
                      partTitle(t, line.item)}
                  </th>
                  <td>{metricValue("cost", line.costUsdMonth)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>
    </section>
  );
}
