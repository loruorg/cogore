import { boardColor } from "./color";
import { LabelAtlas } from "./gl-atlas";
import { RenderGrid } from "./gl-grid";
import { RendererCapacityError } from "./renderer-capacity";
import type { Primitive } from "./scene";
import { sceneGroups } from "./scene-cache";
/** Geometry, style, color, texture rect, motion, paint (slot, role, index, blur). */
export const SCENE_FLOATS = 24;
const ROW_FLOATS = 4096;

interface CachedSpan<T> {
  source: T;
  at: number;
  span: number;
}

export class SceneBuffer {
  data = new Float32Array(16 * 1024);
  count = 0;
  dirtyRows = new Uint8Array(4);
  /** Text raster scale: device pixels per world unit, in half-octave steps. */
  textScale = 1;
  private readonly chunks: CachedSpan<Primitive>[] = [];
  private readonly groups: (CachedSpan<readonly Primitive[]> & { offset: number })[] = [];
  readonly grid = new RenderGrid();
  readonly atlas = new LabelAtlas();
  private readonly colorCache = new Map<string, readonly number[]>();
  color(css: string): readonly number[] {
    const found = this.colorCache.get(css);
    if (found) return found;
    const color = boardColor(css);
    this.colorCache.set(css, color);
    return color;
  }
  private ensure() {
    if ((this.count + 1) * SCENE_FLOATS <= this.data.length) return;
    const next = new Float32Array(this.data.length * 2);
    next.set(this.data);
    this.data = next;
    const rows = new Uint8Array(Math.ceil(next.length / ROW_FLOATS));
    rows.set(this.dirtyRows);
    this.dirtyRows = rows;
  }
  private write(at: number, value: number) {
    const rounded = Math.fround(value);
    if (this.data[at] === rounded) return;
    this.data[at] = rounded;
    this.dirtyRows[Math.floor(at / ROW_FLOATS)] = 1;
  }
  private index() {
    const at = this.count * SCENE_FLOATS;
    const x = this.data[at] ?? 0,
      y = this.data[at + 1] ?? 0,
      z = this.data[at + 2] ?? 0,
      w = this.data[at + 3] ?? 0;
    const kind = this.data[at + 4] ?? 0,
      a = this.data[at + 5] ?? 0,
      b = this.data[at + 6] ?? 0;
    // A soft box reaches two blur widths past its edge; the widest zoom out is about 0.2.
    const pad = kind === 0 ? a / 2 + 2 : kind === 4 ? 12 + b * 10 : Math.max(0, b) / 2 + 2;
    if (kind === 0)
      this.grid.add(
        this.count,
        Math.min(x, z) - pad,
        Math.min(y, w) - pad,
        Math.abs(z - x) + pad * 2,
        Math.abs(w - y) + pad * 2,
      );
    else if (kind === 2)
      this.grid.add(
        this.count,
        Math.min(x, z, a),
        Math.min(y, w, b),
        Math.max(x, z, a) - Math.min(x, z, a),
        Math.max(y, w, b) - Math.min(y, w, b),
      );
    else this.grid.add(this.count, x - pad, y - pad, z + pad * 2, w + pad * 2);
    this.count++;
  }
  private add(
    geometry: readonly number[],
    style: readonly number[],
    color: readonly number[],
    uv: readonly number[] = [0, 0, 0, 0],
    item?: Primitive,
    distance = 0,
    length = 0,
  ) {
    this.ensure();
    const at = this.count * SCENE_FLOATS;
    const motion = item?.motion;
    for (let i = 0; i < 4; i++) {
      this.write(at + i, geometry[i] ?? 0);
      this.write(
        at + 4 + i,
        i === 3
          ? motion?.kind === "solder"
            ? 1
            : motion?.kind === "energize"
              ? 2
              : motion?.kind === "march"
                ? 3
                : motion?.kind === "breathe"
                  ? 4
                  : 0
          : (style[i] ?? 0),
      );
      this.write(at + 8 + i, color[i] ?? 0);
      this.write(at + 12 + i, uv[i] ?? 0);
    }
    this.write(at + 16, motion?.start ?? -1);
    this.write(
      at + 17,
      motion?.kind === "march"
        ? Math.max(1200, motion.cycle)
        : motion?.kind === "solder"
          ? 90
          : motion?.kind === "breathe"
            ? 1600
            : 280,
    );
    this.write(at + 18, distance);
    this.write(at + 19, length);
    this.write(at + 20, item?.slot ?? -1);
    this.write(at + 21, item?.role ?? 0);
    this.write(at + 22, item?.index ?? 0);
    this.write(at + 23, item?.kind === "path" ? (item.blur ?? 0) : 0);
    this.index();
  }
  private reserve(end: number) {
    // Keep short trace changes inside their own slots. Empty slots are not drawn.
    while (this.count < end) {
      this.ensure();
      this.grid.remove(this.count++);
    }
  }
  build(primitives: readonly Primitive[], textScale = this.textScale) {
    if (textScale !== this.textScale) {
      // Every label moves to a new raster size. Old atlas entries stay for a zoom back.
      this.textScale = textScale;
      this.chunks.length = this.groups.length = 0;
    }
    try {
      this.buildScene(primitives);
    } catch (error) {
      if (!(error instanceof RendererCapacityError)) throw error;
      // Discard old labels once. A board that is still too large uses Canvas.
      this.atlas.reset();
      this.chunks.length = this.groups.length = 0;
      this.buildScene(primitives);
      this.dirtyRows.fill(1);
    }
  }
  private buildScene(primitives: readonly Primitive[]) {
    this.count = 0;
    this.dirtyRows.fill(0);
    let offset = 0;
    const groups = sceneGroups(primitives);
    if (groups)
      for (let index = 0; index < groups.length; index++) {
        const group = groups[index];
        if (!group) continue;
        const cached = this.groups[index];
        const at = this.count;
        if (cached?.source === group && cached.at === at && cached.offset === offset) {
          // A retained part or link has the same paint order and GPU address.
          this.count += cached.span;
        } else {
          for (let i = 0; i < group.length; i++) {
            const item = group[i];
            if (item) this.cachedPrimitive(item, offset + i);
          }
          if (cached) {
            cached.source = group;
            cached.at = at;
            cached.span = this.count - at;
            cached.offset = offset;
          } else this.groups[index] = { source: group, at, span: this.count - at, offset };
        }
        offset += group.length;
      }
    // Placement previews are not retained groups.
    for (; offset < primitives.length; offset++) {
      const item = primitives[offset];
      if (item) this.cachedPrimitive(item, offset);
    }
    // Retain only the current frame. Old drag geometry must not grow a weak-key table.
    this.groups.length = groups?.length ?? 0;
    this.chunks.length = primitives.length;
    this.grid.trim(this.count);
  }
  private cachedPrimitive(item: Primitive, index: number) {
    const chunk = this.chunks[index];
    const at = this.count * SCENE_FLOATS;
    if (chunk?.source === item && chunk.at === at) {
      this.count += chunk.span;
      return;
    }
    // Immutable primitives are the backing store. Regenerate only a new or relocated item,
    // instead of allocating a separate ArrayBuffer for every pad changed during a drag.
    this.primitive(item);
    const length = this.count - at / SCENE_FLOATS;
    const span =
      chunk?.source === item
        ? chunk.span
        : item.kind === "path" && item.reserve
          ? Math.max(item.reserve, 2 ** Math.ceil(Math.log2(length || 1)))
          : length;
    this.reserve(at / SCENE_FLOATS + span);
    if (chunk) {
      chunk.source = item;
      chunk.at = at;
      chunk.span = span;
    } else {
      this.chunks[index] = {
        source: item,
        at,
        span,
      };
    }
  }
  private primitive(item: Primitive) {
    const color = this.color(item.color);
    if (item.kind === "text") {
      const entry = this.atlas.get(item, this.textScale);
      this.add(
        [
          item.point.x - entry.left - (item.align === "center" ? entry.advance / 2 : 0),
          item.point.y - entry.top,
          entry.width,
          entry.height,
        ],
        [3, 0, 0, 0],
        color,
        [entry.x, entry.y, entry.w, entry.h],
        item,
      );
      return;
    }
    const points = item.points,
      first = points[0];
    if (!first) return;
    // A rounded box is one shape: its four corners and a radius.
    if (item.radius !== undefined && item.closed && points.length === 4) {
      let minX = Infinity,
        minY = Infinity,
        maxX = -Infinity,
        maxY = -Infinity;
      for (const point of points) {
        minX = Math.min(minX, point.x);
        minY = Math.min(minY, point.y);
        maxX = Math.max(maxX, point.x);
        maxY = Math.max(maxY, point.y);
      }
      const geometry = [minX, minY, maxX - minX, maxY - minY],
        radius = Math.max(0, item.radius);
      if (item.blur) {
        this.add(
          geometry,
          [4, radius, item.blur, 0],
          this.color(item.fill ?? item.color),
          undefined,
          item,
        );
        return;
      }
      if (item.fill) this.add(geometry, [1, radius, -1, 0], this.color(item.fill), undefined, item);
      if (item.width > 0) this.add(geometry, [1, radius, item.width, 0], color, undefined, item);
      return;
    }
    if (item.fill)
      for (let i = 1; i < points.length - 1; i++) {
        const a = points[i],
          b = points[i + 1];
        if (a && b)
          this.add(
            [first.x, first.y, a.x, a.y],
            [2, b.x, b.y, 0],
            this.color(item.fill),
            // Barycentric zero edges: a-b, first-b, first-a. Internal fan edges stay solid.
            [1, Number(i === points.length - 2), Number(i === 1), 0],
            item,
          );
      }
    const segments = points.length - 1 + Number(!!item.closed);
    let total = 0;
    if (item.motion?.kind === "energize")
      for (let i = 0; i < segments; i++) {
        const a = points[i],
          b = points[(i + 1) % points.length];
        if (a && b) total += Math.hypot(b.x - a.x, b.y - a.y);
      }
    let distance = 0;
    for (let i = 0; i < segments; i++) {
      const a = points[i],
        b = points[(i + 1) % points.length];
      if (!a || !b) continue;
      const dx = b.x - a.x,
        dy = b.y - a.y,
        length = Math.hypot(dx, dy);
      if (!item.dash?.length)
        this.add(
          [a.x, a.y, b.x, b.y],
          [0, item.width, 0, 0],
          color,
          undefined,
          item,
          distance,
          total,
        );
      else {
        const period = item.dash.reduce((sum, n) => sum + n, 0);
        if (period <= 0) continue;
        let at = 0;
        while (at < length) {
          let phase = (distance + at) % period,
            index = 0;
          while (index < item.dash.length - 1 && phase >= (item.dash[index] ?? 0)) {
            phase -= item.dash[index] ?? 0;
            index++;
          }
          const end = Math.min(length, at + Math.max(0.001, (item.dash[index] ?? 0) - phase));
          if (index % 2 === 0)
            this.add(
              [
                a.x + (dx * at) / length,
                a.y + (dy * at) / length,
                a.x + (dx * end) / length,
                a.y + (dy * end) / length,
              ],
              [0, item.width, 0, 0],
              color,
              undefined,
              item,
            );
          at = end;
        }
      }
      distance += length;
    }
  }
}
