import type { PartGauge, Span } from "@cogore/schema";
import { effect, signal } from "@preact/signals-core";
import type { Point } from "../doc/schema";
import { type FlightOptions, flyTo, flyToFit, stopCamera, zoomBy } from "../input/camera";
import { linkTargets } from "../input/connect";
import { placementTraces } from "../input/placement";
import type { BoardModel, Camera } from "../model/board";
import { linkPorts } from "../route/ports";
import type { RouteRequest } from "../route/router";
import { type BoardRenderer, canvasRenderer } from "./canvas";
import { previewNodes } from "./display-geometry";
import { firstLiveFrame } from "./first-live-frame";
import { type LinkRate, liveLabels, sameLabels } from "./live";
import { BoardMotion } from "./motion";
import { HINT_CYCLE_MS, LinkPaint, type OverlayState, overlayPrimitives } from "./overlay";
import { QualityGovernor, type RenderQuality } from "./quality";
import { reducedMotion, watchReducedMotion } from "./reduced-motion";
import { RendererUnavailableError } from "./renderer-capacity";
import {
  type BoardColors,
  boardUnitDefaults,
  type DisplayOptions,
  type LiveLabels,
  type Primitive,
  scenePrimitives,
  zoomStep,
} from "./scene";
import { SceneCache } from "./scene-cache";
import { svgRenderer } from "./svg-renderer";
import { streamLoad, Traffic, type TrafficSource } from "./traffic";
import type { WorkerRenderer } from "./worker-renderer";

export function colorsFromElement(element: Element): BoardColors {
  const css = getComputedStyle(element);
  const read = (key: string) => css.getPropertyValue(`--${key}`).trim();
  return {
    mask: read("mask"),
    maskRaised: read("mask-raised"),
    silk: read("silk"),
    silkMuted: read("silk-muted"),
    copper: read("copper"),
    copperHot: read("copper-hot"),
    pad: read("pad"),
    chip: read("chip"),
    chipInk: read("chip-ink"),
    signal: read("signal"),
    ok: read("ok"),
    warn: read("warn") || read("hot"),
    hot: read("hot"),
    fail: read("fail"),
  };
}

/** Text and data that the page gives the board: names, prices and unit patterns. */
export type BoardDisplay = Pick<
  DisplayOptions,
  "partTitle" | "partDetail" | "prices" | "zoneDetail" | "units" | "formatNumber"
>;

/** Board text from measured rates changes at most this often. */
const LIVE_MS = 500;

/**
 * Without fast WebGL, the browser can draw on the processor. It accepts frames faster than it
 * draws them, and the queue then freezes the whole window. So the canvas draws every second one.
 */
const SLOW_FRAME_MS = 30;

/** A reduced board draws end states only. Nothing shimmers. */
const still = (quality: RenderQuality): RenderQuality => ({
  density: 1,
  shimmer: false,
  dpr: quality.dpr,
  streamThreshold: 1,
});

/** `auto` measures WebGL and falls back to the 2D canvas. `webgl` skips the measurement. */
export type RendererChoice = "auto" | "webgl" | "canvas";

export function boardView(
  host: HTMLElement,
  model: BoardModel,
  choice: RendererChoice = "auto",
  initialMetrics?: ReadonlyMap<string, PartGauge>,
  onFirstLiveFrame?: () => void,
  labels?: BoardDisplay,
) {
  const useWorker =
    choice !== "canvas" &&
    typeof OffscreenCanvas !== "undefined" &&
    typeof HTMLCanvasElement.prototype.transferControlToOffscreen === "function";
  let renderer: BoardRenderer<HTMLCanvasElement | SVGSVGElement> = useWorker
    ? svgRenderer()
    : canvasRenderer(document.createElement("canvas"));
  let pendingWorker: WorkerRenderer | undefined, activeWorker: WorkerRenderer | undefined;
  renderer.canvas.setAttribute("aria-hidden", "true");
  host.append(renderer.canvas);
  host.dataset.renderer = useWorker ? "svg" : "canvas";
  const traffic = new Traffic();
  const quality = new QualityGovernor();
  let renderDpr = Math.min(devicePixelRatio || 1, quality.dpr);
  traffic.lastWall = performance.now();
  traffic.visibility(!document.hidden, traffic.lastWall);
  let reduced = reducedMotion();
  let blockedEpoch: number | undefined;
  let removeTraffic: (() => void) | undefined;
  let currentSource: TrafficSource | null | undefined;
  let traceDirty = true,
    nextReduced = 0;
  let reducedPrimitives: Primitive[] = [];
  let destroyed = false,
    slow = false,
    drawnAt = -Infinity,
    frame = 0,
    routeRevision = 0;
  // Measured rates and loads as board text. Rebuilt at most twice a second.
  let live: LiveLabels | undefined;
  let gauges: ReadonlyMap<string, PartGauge> | undefined;
  let liveTimer: ReturnType<typeof setTimeout> | undefined;
  let nextLive = 0,
    liveRevision = -1,
    gaugeRevision = 0,
    liveGauges = -1;
  let display: BoardDisplay = { ...labels };
  let units = display.units ? { ...boardUnitDefaults, ...display.units } : boardUnitDefaults;
  let preview: DisplayOptions["preview"];
  let placement: DisplayOptions["placement"];
  let colors = colorsFromElement(host);
  let labelSize = 14;
  let primitives: Primitive[] = [];
  const sceneCache = new SceneCache();
  const motion = new BoardMotion(model.scene, performance.now());
  if (initialMetrics) motion.gauges(initialMetrics, performance.now(), true);
  let dirty = true;
  let labelZoom = -1;
  let combined: Primitive[] = [],
    combinedBase: Primitive[] | undefined,
    combinedReduced: Primitive[] | undefined;
  const pauseWaiters = new Set<() => void>();
  const settleWaiters = new Set<{ deadline: number; resolve: () => void }>();
  const coolWaiters = new Set<{ threshold: number; resolve: () => void }>();
  let pausePaint = 0;
  // Last frame cost on the input thread, in ms. The worker adds its own draw time.
  let mainCost = 0,
    presented = 0;
  // Drag and placement feel.
  let dragStart: Map<string, Point> | undefined;
  let ghostTarget: DisplayOptions["placement"];
  let ghostPoint: Point | undefined;
  let ghostWall = 0;
  let lastGhost: { point: Point; type: string; at: number } | undefined;
  // Interaction marks: link drags, targets, hover, handles and hints.
  const linkPaint = new LinkPaint();
  let linkMoving = false,
    slowTimer: ReturnType<typeof setTimeout> | undefined;
  let hint: OverlayState["hint"];
  let spliceKey = "",
    splice: string[] = [];
  let toolKey = "",
    toolTargets: OverlayState["tool"];
  /** Traces that can take the part of a tray drag. Computed once per part type and edit. */
  const spliceTraces = (type: string) => {
    const key = `${type}:${model.scene.revision.peek()}`;
    if (key !== spliceKey) {
      spliceKey = key;
      splice = [];
      for (const trace of placementTraces(model, type)) splice.push(trace.id);
    }
    return splice;
  };
  /** Targets of the selected part while the connect tool is on. */
  const connectToolTargets = () => {
    const selection = model.selection.peek();
    const id = selection.size === 1 ? [...selection][0] : undefined;
    if (model.tool.peek() !== "connect" || !id || model.scene.nodes.get(id)?.kind !== "part")
      return undefined;
    const key = `${id}:${model.scene.revision.peek()}:${model.canEditLinks}`;
    if (key !== toolKey) {
      toolKey = key;
      toolTargets = { source: id, targets: linkTargets(model, id) };
    }
    return toolTargets;
  };
  const overlay = (): OverlayState => {
    const selection = model.selection.peek();
    const one = selection.size === 1 ? [...selection][0] : undefined;
    return {
      hover: model.hover.peek(),
      handles: model.linkHandles.peek() && model.canEditLinks,
      selected: one && model.scene.nodes.get(one)?.kind === "part" ? one : null,
      link: linkPaint.link,
      tool: linkPaint.link ? undefined : connectToolTargets(),
      reject: linkPaint.reject,
      hint,
      splice: placement ? spliceTraces(placement.type) : undefined,
      moving: Boolean(preview),
    };
  };
  const firstLive = firstLiveFrame(onFirstLiveFrame, () => requestDraw());
  const offerLiveFrame = () => {
    if (
      !firstLive.needed ||
      traffic.lastSequence < 0 ||
      !traffic.layout ||
      destroyed ||
      document.hidden
    )
      return;
    const image = activeWorker ?? pendingWorker ?? renderer;
    // The setup SVG has geometry but does not draw live traffic.
    if (image.canvas instanceof SVGSVGElement) return;
    const reset = traffic.resetRevision,
      epoch = traffic.layout.epoch,
      layoutRevision = traffic.layout.revision,
      revision = model.scene.revision.peek(),
      camera = { ...model.camera.peek() },
      mode = reduced,
      palette = colors;
    firstLive.offer(
      () => {
        const nextCamera = model.camera.peek();
        return (
          !destroyed &&
          !document.hidden &&
          host.isConnected &&
          host.clientWidth > 0 &&
          host.clientHeight > 0 &&
          image === renderer &&
          !image.pendingResize &&
          (!activeWorker || activeWorker.currentImage) &&
          !dirty &&
          !traceDirty &&
          reduced === mode &&
          colors === palette &&
          model.scene.revision.peek() === revision &&
          nextCamera.x === camera.x &&
          nextCamera.y === camera.y &&
          nextCamera.zoom === camera.zoom &&
          traffic.lastSequence >= 0 &&
          traffic.resetRevision === reset &&
          traffic.layout?.epoch === epoch &&
          traffic.layout.revision === layoutRevision
        );
      },
      activeWorker || pendingWorker ? () => (image as WorkerRenderer).presented() : undefined,
    );
  };
  /** Rates per link id from the latest traffic window, and link brightness from them. */
  const measuredLabels = (): LiveLabels | undefined => {
    const layout = traffic.layout;
    const rates = new Map<string, LinkRate>(),
      loads = new Map<string, number>();
    if (layout && traffic.lastSequence >= 0)
      for (const [link, rate] of traffic.rates) {
        const id = layout.connectionIds[link];
        if (!id || !model.scene.links.has(id)) continue;
        rates.set(id, { rate, reads: Math.min(rate, traffic.readRates.get(link) ?? 0) });
        loads.set(id, streamLoad(rate));
      }
    motion.linkLoads(loads, performance.now(), reduced || document.hidden || !traffic.running);
    if (!rates.size && !gauges?.size) return undefined;
    return liveLabels(model, rates, gauges, units);
  };
  const sceneTime = (now: number) => (reduced ? 1e9 : motion.time(now));
  const drawWith = (target: BoardRenderer<HTMLCanvasElement | SVGSVGElement>, now: number) =>
    target.draw(
      reduced ? combined : primitives,
      model.camera.peek(),
      colors.mask,
      reduced ? undefined : traffic,
      colors,
      reduced ? still(quality) : quality,
      sceneTime(now),
      motion,
    );
  const replaceRenderer = (next: BoardRenderer, kind: "canvas" | "webgl", paint = true) => {
    next.canvas.setAttribute("aria-hidden", "true");
    if (paint) {
      next.resize(host.clientWidth, host.clientHeight, renderDpr);
      try {
        drawWith(next, performance.now());
      } catch (error) {
        next.destroy();
        throw error;
      }
    }
    // The replacement has a complete frame before it becomes visible.
    renderer.canvas.removeEventListener("webglcontextlost", contextLost);
    renderer.canvas.replaceWith(next.canvas);
    renderer.destroy();
    renderer = next;
    host.dataset.renderer = kind;
    if (activeWorker === next) host.dataset.rendererWorker = "true";
    else delete host.dataset.rendererWorker;
    if (kind === "webgl" && activeWorker !== next)
      renderer.canvas.addEventListener("webglcontextlost", contextLost);
    if (kind === "webgl" && motion.active(performance.now())) requestDraw();
  };
  const fallback = () => {
    if (destroyed) return;
    const pending = pendingWorker;
    pendingWorker = undefined;
    activeWorker = undefined;
    pending?.destroy();
    slow = true;
    if (host.dataset.renderer !== "canvas")
      replaceRenderer(canvasRenderer(document.createElement("canvas"), true), "canvas");
    // A pause that waited for the worker ends with the next frame.
    requestDraw();
  };
  const contextLost = (event: Event) => {
    event.preventDefault();
    fallback();
  };
  // A hint draws frames without end. Those frames show the paused board, so they do not
  // hold a pause open.
  const looping = () => Boolean(hint) && !reduced && host.dataset.renderer !== "svg";
  const pausePending = () =>
    Boolean(
      (!looping() && (activeWorker?.pendingFrame || pendingWorker?.pendingFrame || frame)) ||
        dirty ||
        // Heat and meter tweens may continue after a pause; one-shot motion must finish.
        ((activeWorker || pendingWorker || host.dataset.renderer === "webgl") &&
          motion.time(performance.now()) < motion.deadline(false)),
    );
  const updateTrafficState = () => {
    const pending = pausePending();
    if (traffic.running || pending) {
      cancelAnimationFrame(pausePaint);
      pausePaint = 0;
    } else if (pauseWaiters.size && !pausePaint) {
      // The final worker reply must have a paint opportunity before controls unlock.
      pausePaint = requestAnimationFrame(() => {
        if (traffic.running || pausePending()) {
          pausePaint = 0;
          updateTrafficState();
          return;
        }
        pausePaint = requestAnimationFrame(() => {
          pausePaint = 0;
          if (!traffic.running && !pausePending()) {
            for (const resolve of pauseWaiters) resolve();
            pauseWaiters.clear();
          }
          updateTrafficState();
        });
      });
    }
    host.dataset.traffic = reduced
      ? "reduced"
      : traffic.running
        ? "running"
        : pending || pausePaint
          ? "pausing"
          : "paused";
  };
  /** Scene time of the image on screen. A worker image can lag one frame. */
  const shownTime = (now: number) =>
    reduced
      ? Infinity
      : activeWorker
        ? activeWorker.sceneTime
        : renderer.canvas instanceof SVGSVGElement && pendingWorker
          ? pendingWorker.sceneTime
          : motion.time(now);
  const checkWaiters = (now = performance.now()) => {
    if (!settleWaiters.size && !coolWaiters.size) return;
    const shown = shownTime(now);
    for (const waiter of settleWaiters) {
      const deadline = Math.max(waiter.deadline, motion.deadline(false));
      if (reduced || shown >= deadline) {
        settleWaiters.delete(waiter);
        waiter.resolve();
      }
    }
    for (const waiter of coolWaiters) {
      if (
        reduced ? motion.hottest(1e9) <= waiter.threshold : shown >= motion.coolAt(waiter.threshold)
      ) {
        coolWaiters.delete(waiter);
        waiter.resolve();
      }
    }
  };
  const easeGhost = (now: number) => {
    if (!ghostTarget || !ghostPoint) return false;
    const dt = Math.min(64, Math.max(0, now - ghostWall));
    ghostWall = now;
    const k = reduced ? 1 : 1 - Math.exp(-dt / 45);
    const dx = ghostTarget.point.x - ghostPoint.x,
      dy = ghostTarget.point.y - ghostPoint.y;
    const done = Math.hypot(dx, dy) < 0.05;
    ghostPoint = done
      ? { ...ghostTarget.point }
      : { x: ghostPoint.x + dx * k, y: ghostPoint.y + dy * k };
    const next = { ...ghostTarget, point: ghostPoint };
    if (
      !placement ||
      placement.point.x !== next.point.x ||
      placement.point.y !== next.point.y ||
      placement.type !== next.type ||
      placement.linkId !== next.linkId
    ) {
      placement = next;
      dirty = true;
    }
    return !done;
  };
  let ghostMoving = false;
  const drawNow = () => {
    if (destroyed) return;
    const begin = performance.now();
    const now = begin;
    const dpr = Math.min(devicePixelRatio || 1, quality.dpr);
    if (dpr !== renderDpr) {
      renderDpr = dpr;
      renderer.resize(host.clientWidth, host.clientHeight, renderDpr);
      pendingWorker?.resize(host.clientWidth, host.clientHeight, renderDpr);
    }
    traffic.advance(now);
    if (traffic.settleFades()) traceDirty = true;
    ghostMoving = easeGhost(now);
    const linkShown = linkPaint.link,
      rejectShown = linkPaint.reject;
    linkMoving = linkPaint.advance(model, now, reduced);
    if (linkPaint.link !== linkShown || linkPaint.reject !== rejectShown) dirty = true;
    const ghost = placement?.point;
    const occluder: [number, number, number, number] = ghost
      ? [ghost.x - 1 / model.camera.peek().zoom, ghost.y - 1 / model.camera.peek().zoom, 144, 88]
      : [0, 0, 0, 0];
    if (occluder.some((value, index) => value !== traffic.occluder[index])) {
      traffic.occluder = occluder;
      traffic.revision++;
    }
    const liveStale = traffic.revision !== liveRevision || gaugeRevision !== liveGauges;
    // A paused board shows its last measured text in this frame. A later update would change
    // the image after the pause has ended.
    const liveDue = liveStale && (now >= nextLive || !traffic.running);
    if (liveStale && !liveDue && !liveTimer)
      // A running board that stops drawing still gets its last measured text.
      liveTimer = setTimeout(() => {
        liveTimer = undefined;
        requestDraw();
      }, nextLive - now);
    if (liveDue) {
      clearTimeout(liveTimer);
      liveTimer = undefined;
      nextLive = now + LIVE_MS;
      liveRevision = traffic.revision;
      liveGauges = gaugeRevision;
      const next = measuredLabels();
      if (!sameLabels(live, next)) {
        live = next;
        dirty = true;
      }
    }
    if (traceDirty && traffic.layout) {
      traffic.traces.fromModel(model, traffic.layout.connectionIds, preview, (link) =>
        traffic.fading(link),
      );
      traceDirty = false;
    }
    const zoom = model.camera.peek().zoom;
    // Text size and label fit change only at quarter-octave zoom steps. Panning reuses geometry.
    const step = zoomStep(zoom);
    if (dirty || step !== labelZoom) {
      labelZoom = step;
      dirty = false;
      primitives = scenePrimitives(
        model,
        {
          colors,
          ...display,
          labelSize,
          motion,
          ...(live ? { live } : {}),
          zoom: step,
          ...(preview ? { preview } : {}),
          ...(placement ? { placement } : {}),
          decorate: (out, step) => overlayPrimitives(out, model, overlay(), colors, step),
        },
        sceneCache,
      );
    }
    if (reduced && now >= nextReduced) {
      reducedPrimitives = traffic.reducedPrimitives(colors, zoom);
      nextReduced = now + 1000;
    }
    if (reduced && (combinedBase !== primitives || combinedReduced !== reducedPrimitives)) {
      combined = [...primitives, ...reducedPrimitives];
      combinedBase = primitives;
      combinedReduced = reducedPrimitives;
    }
    try {
      drawWith(renderer, now);
      if (pendingWorker) drawWith(pendingWorker, now);
    } catch (error) {
      if (!(error instanceof RendererUnavailableError)) throw error;
      fallback();
    }
    updateTrafficState();
    host.dataset.pulseCount = String(traffic.count);
    host.dataset.streamCount = String(
      reduced ? 0 : (activeWorker?.streamCount ?? traffic.streams.count),
    );
    offerLiveFrame();
    mainCost = performance.now() - begin;
    checkWaiters(now);
  };
  const routing = signal<RouteRequest["mode"]>("trace");
  const worker = new Worker(new URL("../route/worker.ts", import.meta.url), { type: "module" });
  /** True while anything on the board still changes from frame to frame. */
  const animating = (wall: number) =>
    !reduced &&
    (traffic.moving ||
      ghostMoving ||
      linkMoving ||
      (host.dataset.renderer !== "svg" && (motion.active(wall) || Boolean(hint))));
  const requestDraw = () => {
    if (destroyed || frame || document.hidden) return;
    frame = requestAnimationFrame((wall) => {
      frame = 0;
      if (slow && wall - drawnAt < SLOW_FRAME_MS) return requestDraw();
      drawnAt = wall;
      drawNow();
      // The worker reports its own cost when it presents. The input thread measures here.
      if (!activeWorker && !reduced && quality.frame(wall, mainCost)) {
        host.dataset.quality = String(quality.level);
      }
      if (!activeWorker && ++presented % 30 === 0) host.dataset.drawCost = quality.cost.toFixed(2);
      // An idle board renders nothing until a change, input, traffic or motion asks again.
      if (renderer.pendingResize || animating(wall)) requestDraw();
      else {
        quality.idle();
        // Reduced motion still ends a refusal mark on time, with no frames in between.
        if (linkMoving && !slowTimer)
          slowTimer = setTimeout(() => {
            slowTimer = undefined;
            requestDraw();
          }, 100);
      }
    });
  };
  const resize = () => {
    renderDpr = Math.min(devicePixelRatio || 1, quality.dpr);
    renderer.resize(host.clientWidth, host.clientHeight, renderDpr);
    pendingWorker?.resize(host.clientWidth, host.clientHeight, renderDpr);
    // The renderer keeps its old image until the buffer can resize without a GPU wait.
    drawNow();
    if (renderer.pendingResize) requestDraw();
  };
  const resizeObserver = new ResizeObserver(resize);
  resizeObserver.observe(host);
  /** New links of the next layout spawn marks only after their energize head has passed. */
  const prepareLayout = (ids: readonly string[]) => {
    const now = performance.now();
    traffic.advance(now);
    const scene = motion.time(now);
    return ids.map((id) => {
      const start = motion.links.get(id) ?? -1;
      const wait = start >= 0 ? start + 280 - scene : 0;
      return wait > 0 ? traffic.now + wait : 0;
    });
  };
  const unobserve = effect(() => {
    model.scene.revision.value;
    const now = performance.now();
    const born = motion.sync(model.scene, now);
    // A part placed from the ghost eases in from where the ghost was drawn.
    if (lastGhost && now - lastGhost.at < 400 && !reduced) {
      const offsets = new Map<string, { dx: number; dy: number }>();
      for (const id of born) {
        const node = model.scene.nodes.get(id);
        if (!node || node.type !== lastGhost.type) continue;
        const dx = lastGhost.point.x - node.x,
          dy = lastGhost.point.y - node.y;
        if (Math.hypot(dx, dy) > 0.05 && Math.hypot(dx, dy) < 96) offsets.set(id, { dx, dy });
      }
      if (offsets.size) motion.drop(offsets, now);
      lastGhost = undefined;
    }
    if (reduced || document.hidden) motion.finish();
    // A cue on a removed trace or part ends, so an idle board stops drawing frames.
    if (
      hint &&
      !(hint.linkId && model.scene.links.has(hint.linkId)) &&
      !(hint.nodeId && model.scene.nodes.has(hint.nodeId))
    )
      hint = undefined;
    dirty = traceDirty = true;
    blockedEpoch = traffic.layout?.epoch;
    firstLive.reset();
    // Keep traffic on links that survive the edit. Marks on removed links fade out.
    traffic.retain(model.scene.links);
    nextReduced = 0;
    requestDraw();
  });
  const stopSelection = effect(() => {
    model.selection.value;
    dirty = true;
    requestDraw();
  });
  const stopCameraEffect = effect(() => {
    model.camera.value;
    requestDraw();
  });
  const stopInteraction = effect(() => {
    model.hover.value;
    model.linkHandles.value;
    model.tool.value;
    model.readOnly.value;
    model.editingEnabled.value;
    dirty = true;
    requestDraw();
  });
  const stopLinking = effect(() => {
    const value = model.linking.value;
    linkPaint.update(model, value, performance.now());
    dirty = true;
    requestDraw();
  });
  const unroutable = new Set<string>();
  const stopRouting = effect(() => {
    model.scene.revision.value;
    const mode = routing.value;
    const routes: RouteRequest[] = [];
    for (const [id, link] of model.scene.links) {
      if (model.scene.routes.has(id)) continue;
      const ports = linkPorts(model.scene, id);
      if (!ports) continue;
      routes.push({
        id,
        ...ports,
        mode,
        obstacles: [...model.scene.nodes.values()].filter(
          (node) => node.kind === "part" && node.id !== link.from.node && node.id !== link.to.node,
        ),
        ...(link.waypoints ? { waypoints: link.waypoints } : {}),
      });
    }
    if (routes.length) worker.postMessage({ revision: ++routeRevision, routes });
  });
  worker.onmessage = (
    event: MessageEvent<{
      revision: number;
      coordinates: ArrayBuffer;
      routes: Array<{ id: string; offset: number; length: number; complete: boolean }>;
    }>,
  ) => {
    if (event.data.revision !== routeRevision) return;
    const coordinates = new Float32Array(event.data.coordinates);
    for (const route of event.data.routes) {
      const points: Point[] = [];
      for (let i = 0; i < route.length; i++)
        points.push({
          x: coordinates[route.offset + i * 2] ?? 0,
          y: coordinates[route.offset + i * 2 + 1] ?? 0,
        });
      model.scene.routes.set(route.id, points);
      if (route.complete) unroutable.delete(route.id);
      else unroutable.add(route.id);
    }
    dirty = traceDirty = true;
    nextReduced = 0;
    requestDraw();
  };
  const visibility = () => {
    quality.idle();
    traffic.visibility(!document.hidden, performance.now());
    if (document.hidden) {
      activeWorker?.setVisible(false);
      pendingWorker?.setVisible(false);
      motion.finish();
      dirty = true;
      cancelAnimationFrame(frame);
      frame = 0;
      stopCamera(model);
    } else {
      // Prepare the latest scene and frozen clocks before releasing queued worker input.
      drawNow();
      activeWorker?.setVisible(true);
      pendingWorker?.setVisible(true);
      requestDraw();
    }
  };
  document.addEventListener("visibilitychange", visibility);
  const appearance = () => {
    quality.idle();
    reduced = reducedMotion();
    if (reduced) motion.finish();
    nextReduced = 0;
    colors = colorsFromElement(host);
    labelSize =
      Number.parseFloat(getComputedStyle(host).getPropertyValue("--board-label-size")) || 14;
    dirty = true;
    const mode = document.documentElement.dataset.routing;
    if (
      (mode === "trace" || mode === "orthogonal" || mode === "direct") &&
      mode !== routing.peek()
    ) {
      model.scene.routes.clear();
      routing.value = mode;
    }
    requestDraw();
  };
  document.addEventListener("cogore:appearance", appearance);
  const stopReduced = watchReducedMotion(appearance);
  appearance();
  resize();
  if (useWorker)
    void import("./worker-renderer")
      .then((module) => {
        if (destroyed) return;
        const next = module.startWorkerRenderer(choice === "auto");
        pendingWorker = next;
        next.setVisible(!document.hidden);
        next.resize(host.clientWidth, host.clientHeight, renderDpr);
        next.onFailure = () => {
          if (pendingWorker === next || activeWorker === next) fallback();
        };
        next.onPresented = () => {
          if (destroyed || document.hidden) return;
          if (pendingWorker === next) {
            if (motion.active(performance.now())) {
              requestDraw();
              return;
            }
            // Effects can precede the next animation frame. Include those edits before the swap.
            drawNow();
            if (pendingWorker !== next || !next.currentImage) return;
            // The setup SVG shows settled motion. Do not replace it with an older animation pose.
            if (!motion.settled(next.sceneTime)) return;
            pendingWorker = undefined;
            activeWorker = next;
            replaceRenderer(next, "webgl", false);
            quality.idle();
          }
          if (activeWorker === next) {
            host.dataset.streamCount = String(reduced ? 0 : next.streamCount);
            // Draw cost: input thread work for this frame plus the worker draw time.
            if (++presented % 30 === 0) host.dataset.drawCost = quality.cost.toFixed(2);
            if (!reduced && quality.frame(performance.now(), mainCost + next.drawMs)) {
              host.dataset.quality = String(quality.level);
              requestDraw();
            }
          }
          checkWaiters();
          updateTrafficState();
        };
        void next.ready
          .then(() => {
            if (!destroyed && pendingWorker === next) drawNow();
          })
          .catch(() => {
            if (!destroyed && pendingWorker === next) fallback();
          });
        drawNow();
      })
      .catch(() => {
        if (!destroyed) fallback();
      });
  else if (choice !== "canvas")
    void import("./webgl")
      .then((module) => module.measuredWebgl(choice === "auto"))
      .then((next) => {
        if (destroyed) {
          next.destroy();
          return;
        }
        replaceRenderer(next, "webgl");
      })
      .catch(() => {
        host.dataset.renderer = "canvas";
      });
  const size = () => ({ width: host.clientWidth, height: host.clientHeight });
  return {
    redraw: requestDraw,
    whenPaused() {
      return new Promise<void>((resolve) => {
        pauseWaiters.add(resolve);
        updateTrafficState();
      });
    },
    /**
     * Resolve when the one-shot motion now on screen has finished: part land and settle,
     * pad solder, trace energize, crack and heal, and heat or meter tweens that are already
     * running. Later gauge tweens do not delay it. Reduced motion resolves on the next check.
     */
    whenSettled() {
      return new Promise<void>((resolve) => {
        settleWaiters.add({ deadline: motion.deadline(true), resolve });
        checkWaiters();
        requestDraw();
      });
    },
    /** Resolve when no part shows heat above `threshold` (0 to 1) and every cool-down is done. */
    whenCool(threshold = 0.6) {
      return new Promise<void>((resolve) => {
        coolWaiters.add({ threshold, resolve });
        checkWaiters();
        requestDraw();
      });
    },
    /** Fly the camera to a target. Input stops the flight. Reduced motion jumps. */
    flyTo(camera: Camera, options: FlightOptions = {}) {
      return flyTo(model, camera, { ...size(), ...options });
    },
    /** Animated fit of the whole board. `padding` is in CSS px. */
    fit(padding = host.clientWidth < 640 ? 32 : 64, options: FlightOptions = {}) {
      const { width, height } = size();
      return flyToFit(model, width, height, padding, options);
    },
    /** Animated zoom around the view center, or around `anchor` in CSS px of the board. */
    zoomBy(factor: number, anchor?: Point, options: FlightOptions = {}) {
      const { width, height } = size();
      return zoomBy(model, factor, width, height, anchor, options);
    },
    /** End any camera flight or glide now. */
    stopCamera() {
      stopCamera(model);
    },
    trafficSource(source?: TrafficSource | null, span?: Span) {
      traffic.setSpan(span);
      firstLive.reset();
      removeTraffic?.();
      // The same source after an edit keeps its marks. They map to the next layout by id.
      if (source !== currentSource || !source) {
        traffic.clear();
        traffic.layout = undefined;
        blockedEpoch = undefined;
        nextLive = 0;
        liveRevision = -1;
      }
      currentSource = source;
      traceDirty = true;
      nextReduced = 0;
      removeTraffic = source?.onFrame((frame, layout) => {
        if (layout.epoch === blockedEpoch) return;
        if (
          traffic.layout?.epoch !== layout.epoch ||
          traffic.layout?.revision !== layout.revision
        ) {
          traceDirty = true;
          nextReduced = 0;
        }
        const first = traffic.lastSequence < 0 || traffic.layout?.epoch !== layout.epoch;
        const ready =
          traffic.layout?.epoch !== layout.epoch ? prepareLayout(layout.connectionIds) : undefined;
        traffic.ingest(frame, layout, performance.now(), ready);
        if (first) nextReduced = 0;
        if (!reduced || performance.now() >= nextReduced) requestDraw();
      });
      requestDraw();
    },
    trafficControl(running: boolean, speed = 1) {
      quality.idle();
      traffic.control(running, speed, performance.now());
      if (!running) nextReduced = 0;
      if (!running) {
        // Pausing settles measured tweens. Land, energize and settle can finish.
        motion.finish(true);
      }
      requestDraw();
    },
    metrics(value: ReadonlyMap<string, PartGauge>) {
      gauges = value.size ? value : undefined;
      gaugeRevision++;
      // Gauges write the state texture only. Board text follows at most twice a second.
      // A paused board still eases to new values, so a check result cools the part visibly.
      motion.gauges(
        value,
        performance.now(),
        reduced || document.hidden || renderer.canvas instanceof SVGSVGElement,
      );
      checkWaiters();
      if (reduced && traffic.running && performance.now() < nextReduced) return;
      requestDraw();
    },
    preview(value: DisplayOptions["preview"]) {
      const previous = preview;
      preview = value;
      if (!reduced && value && !dragStart) {
        // Lift the dragged parts: 1 px up and left, with the drag shadow.
        dragStart = new Map();
        for (const id of previewNodes(model.scene, { ids: value.ids, dx: 1, dy: 0 })) {
          const node = model.scene.nodes.get(id);
          if (node) dragStart.set(id, { x: node.x, y: node.y });
        }
        motion.lift(dragStart.keys(), true);
      } else if (!value && dragStart) {
        // Release: each part eases from its shown place to its stored, snapped place.
        const offsets = new Map<string, { dx: number; dy: number }>();
        for (const [id, start] of dragStart) {
          const node = model.scene.nodes.get(id);
          if (!node || !previous) continue;
          const dx = start.x + previous.dx - node.x,
            dy = start.y + previous.dy - node.y;
          if (Math.hypot(dx, dy) > 0.01) offsets.set(id, { dx, dy });
        }
        motion.lift(dragStart.keys(), false);
        motion.drop(offsets, performance.now());
        dragStart = undefined;
      }
      dirty = traceDirty = true;
      nextReduced = 0;
      requestDraw();
    },
    placement(value: DisplayOptions["placement"]) {
      if (!value) {
        if (ghostPoint && ghostTarget)
          lastGhost = { point: ghostPoint, type: ghostTarget.type, at: performance.now() };
        ghostTarget = ghostPoint = placement = undefined;
      } else {
        // The ghost glides toward each snapped grid point instead of jumping between them.
        if (!ghostPoint || reduced || ghostTarget?.type !== value.type) {
          ghostPoint = { ...value.point };
          placement = value;
        }
        ghostTarget = value;
        ghostWall = performance.now();
      }
      dirty = true;
      requestDraw();
    },
    /**
     * A calm attention cue: a slow marching outline around a trace (`linkId`), a part
     * (`nodeId`), or both. One dash length moves per 1.6 s. Reduced motion shows it still.
     * Pass null or nothing to remove it. A removed trace or part ends its cue.
     */
    hint(target?: { linkId?: string; nodeId?: string } | null) {
      const linkId = target?.linkId,
        nodeId = target?.nodeId;
      if (hint && hint.linkId === linkId && hint.nodeId === nodeId) return;
      hint =
        linkId || nodeId
          ? {
              linkId,
              nodeId,
              start: Math.floor(motion.time(performance.now()) / HINT_CYCLE_MS) * HINT_CYCLE_MS,
            }
          : undefined;
      dirty = true;
      requestDraw();
    },
    /** Change names, prices or unit patterns without a new renderer. */
    display(next: BoardDisplay) {
      display = { ...next };
      units = display.units ? { ...boardUnitDefaults, ...display.units } : boardUnitDefaults;
      nextLive = 0;
      liveRevision = -1;
      dirty = true;
      requestDraw();
    },
    unroutable,
    destroy() {
      destroyed = true;
      firstLive.dispose();
      cancelAnimationFrame(pausePaint);
      for (const resolve of pauseWaiters) resolve();
      pauseWaiters.clear();
      for (const waiter of settleWaiters) waiter.resolve();
      settleWaiters.clear();
      for (const waiter of coolWaiters) waiter.resolve();
      coolWaiters.clear();
      stopCamera(model);
      pendingWorker?.destroy();
      pendingWorker = undefined;
      cancelAnimationFrame(frame);
      unobserve();
      stopSelection();
      removeTraffic?.();
      stopCameraEffect();
      stopInteraction();
      stopLinking();
      clearTimeout(slowTimer);
      clearTimeout(liveTimer);
      stopRouting();
      resizeObserver.disconnect();
      worker.terminate();
      renderer.canvas.removeEventListener("webglcontextlost", contextLost);
      renderer.destroy();
      document.removeEventListener("visibilitychange", visibility);
      document.removeEventListener("cogore:appearance", appearance);
      stopReduced();
    },
  };
}

export type BoardView = ReturnType<typeof boardView>;
