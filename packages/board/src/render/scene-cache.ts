import type { BoardLinkSnapshot, Point } from "../doc/schema";
import type { Rect, SceneNode } from "../model/scene";
import type { NodeMotion } from "./motion";
import type { BoardColors, Primitive } from "./scene";

const generations = new WeakMap<Primitive[], number>();
export const sceneGeneration = (primitives: Primitive[]) => generations.get(primitives) ?? 0;
const groups = new WeakMap<readonly Primitive[], Primitive[][]>();
export const sceneGroups = (primitives: readonly Primitive[]) => groups.get(primitives);

/** Restore retained groups after a worker transfer, without changing unchanged group objects. */
export function retainSceneGroups(primitives: Primitive[], retained: Primitive[][]) {
  groups.set(primitives, retained);
  generations.set(primitives, (generations.get(primitives) ?? 0) + 1);
}

interface NodePaint {
  source: SceneNode;
  x: number;
  y: number;
  dx: number;
  dy: number;
  selected: boolean;
  /** Label zoom step. Gauges are state, not geometry, so they are not part of the key. */
  zoom: number;
  primitives: Primitive[];
  motion: NodeMotion | undefined;
  slot: number;
  /** Measured text and load shown on the package. */
  text: string;
}
interface LinkPaint {
  source: BoardLinkSnapshot;
  route: Point[] | undefined;
  ax: number;
  ay: number;
  bx: number;
  by: number;
  selected: boolean;
  zoom: number;
  primitives: Primitive[];
  motionStart: number;
  obstacles: readonly Rect[] | undefined;
  slot: number;
  /** Measured rate text on the label. */
  text: string;
}

/** Cache per object. Gauge and drag updates retain unrelated geometry. */
export class SceneCache {
  private readonly frames: [Primitive[], Primitive[]] = [[], []];
  private readonly frameGroups: [Primitive[][], Primitive[][]] = [[], []];
  private frame = 0;
  private generation = 0;
  output() {
    this.frame = 1 - this.frame;
    const result = this.frames[this.frame] as Primitive[];
    result.length = 0;
    const retained = this.frameGroups[this.frame] as Primitive[][];
    retained.length = 0;
    groups.set(result, retained);
    generations.set(result, ++this.generation);
    return result;
  }
  private readonly nodes = new Map<string, NodePaint>();
  private readonly links = new Map<string, LinkPaint>();
  private colors: BoardColors | undefined;
  private labelSize = 0;
  private partTitle: ((type: string, id: string) => string) | undefined;
  private partDetail: ((type: string, id: string) => string) | undefined;
  private settings: readonly unknown[] = [];
  private group(primitives: Primitive[]) {
    this.frameGroups[this.frame]?.push(primitives);
    return primitives;
  }
  prepare(
    colors: BoardColors,
    labelSize: number,
    nodes: ReadonlyMap<string, SceneNode>,
    links: ReadonlyMap<string, BoardLinkSnapshot>,
    partTitle?: (type: string, id: string) => string,
    partDetail?: (type: string, id: string) => string,
    /** Other display settings. A changed item clears the cache. */
    settings: readonly unknown[] = [],
  ) {
    if (
      colors !== this.colors ||
      labelSize !== this.labelSize ||
      partTitle !== this.partTitle ||
      partDetail !== this.partDetail ||
      settings.length !== this.settings.length ||
      settings.some((item, i) => item !== this.settings[i])
    ) {
      this.settings = settings.slice();
      this.nodes.clear();
      this.links.clear();
      this.colors = colors;
      this.labelSize = labelSize;
      this.partTitle = partTitle;
      this.partDetail = partDetail;
    }
    for (const id of this.nodes.keys()) if (!nodes.has(id)) this.nodes.delete(id);
    for (const id of this.links.keys()) if (!links.has(id)) this.links.delete(id);
  }
  node(
    source: SceneNode,
    dx: number,
    dy: number,
    selected: boolean,
    zoom: number,
    motion?: NodeMotion,
    slot = -1,
    text = "",
  ) {
    const found = this.nodes.get(source.id);
    return found &&
      found.source === source &&
      found.x === source.x &&
      found.y === source.y &&
      found.dx === dx &&
      found.dy === dy &&
      found.selected === selected &&
      found.zoom === zoom &&
      found.motion === motion &&
      found.slot === slot &&
      found.text === text
      ? this.group(found.primitives)
      : undefined;
  }
  keepNode(
    source: SceneNode,
    dx: number,
    dy: number,
    selected: boolean,
    zoom: number,
    primitives: Primitive[],
    motion?: NodeMotion,
    slot = -1,
    text = "",
  ) {
    this.group(primitives);
    this.nodes.set(source.id, {
      source,
      x: source.x,
      y: source.y,
      dx,
      dy,
      selected,
      zoom,
      primitives,
      motion,
      slot,
      text,
    });
  }
  link(
    id: string,
    source: BoardLinkSnapshot,
    route: Point[] | undefined,
    a: Point,
    b: Point,
    selected: boolean,
    zoom: number,
    motionStart = -1,
    obstacles?: readonly Rect[],
    slot = -1,
    text = "",
  ) {
    const found = this.links.get(id);
    return found &&
      found.source === source &&
      found.route === route &&
      found.ax === a.x &&
      found.ay === a.y &&
      found.bx === b.x &&
      found.by === b.y &&
      found.selected === selected &&
      found.zoom === zoom &&
      found.motionStart === motionStart &&
      // Labels avoid parts, so a moved part can move a label.
      (!zoom || found.obstacles === obstacles) &&
      found.slot === slot &&
      found.text === text
      ? this.group(found.primitives)
      : undefined;
  }
  keepLink(
    id: string,
    source: BoardLinkSnapshot,
    route: Point[] | undefined,
    a: Point,
    b: Point,
    selected: boolean,
    zoom: number,
    primitives: Primitive[],
    motionStart = -1,
    obstacles?: readonly Rect[],
    slot = -1,
    text = "",
  ) {
    this.group(primitives);
    this.links.set(id, {
      source,
      route,
      ax: a.x,
      ay: a.y,
      bx: b.x,
      by: b.y,
      selected,
      zoom,
      primitives,
      motionStart,
      obstacles,
      slot,
      text,
    });
  }
}
