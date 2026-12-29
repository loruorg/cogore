const CELL = 256;
/** Numeric cell keys and fixed output storage keep camera queries free of temporary arrays. */
export class RenderGrid {
  private readonly cells = new Map<number, Map<number, Set<number>>>();
  private readonly broad = new Set<number>();
  private readonly locations = new Map<
    number,
    { minX: number; minY: number; maxX: number; maxY: number }
  >();
  private marks = new Uint32Array(1024);
  private stamp = 0;
  private total = 0;
  visible = new Uint32Array(1024);
  private sorted = this.visible.subarray(0, 0);
  count = 0;
  revision = 0;
  private minX = Infinity;
  private minY = Infinity;
  private maxX = Infinity;
  private maxY = Infinity;
  private readonly visit = (index: number) => this.append(index);
  private readonly visitLocation = (_bounds: unknown, index: number) => this.append(index);
  clear() {
    this.cells.clear();
    this.broad.clear();
    this.locations.clear();
    this.total = 0;
    this.minX = Infinity;
  }
  add(index: number, x: number, y: number, w: number, h: number) {
    this.total = Math.max(this.total, index + 1);
    const minX = Math.floor(x / CELL),
      maxX = Math.floor((x + w) / CELL),
      minY = Math.floor(y / CELL),
      maxY = Math.floor((y + h) / CELL);
    const previous = this.locations.get(index);
    if (
      previous &&
      previous.minX === minX &&
      previous.minY === minY &&
      previous.maxX === maxX &&
      previous.maxY === maxY
    )
      return;
    this.remove(index);
    this.locations.set(index, { minX, minY, maxX, maxY });
    this.minX = Infinity;
    if ((maxX - minX + 1) * (maxY - minY + 1) > 256) {
      this.broad.add(index);
      return;
    }
    for (let cx = minX; cx <= maxX; cx++) {
      let column = this.cells.get(cx);
      if (!column) {
        column = new Map();
        this.cells.set(cx, column);
      }
      for (let cy = minY; cy <= maxY; cy++) {
        let cell = column.get(cy);
        if (!cell) {
          cell = new Set();
          column.set(cy, cell);
        }
        cell.add(index);
      }
    }
  }
  remove(index: number) {
    const previous = this.locations.get(index);
    if (!previous) return;
    if (!this.broad.delete(index)) {
      for (let x = previous.minX; x <= previous.maxX; x++) {
        const column = this.cells.get(x);
        if (!column) continue;
        for (let y = previous.minY; y <= previous.maxY; y++) {
          const cell = column.get(y);
          cell?.delete(index);
          if (cell?.size === 0) column.delete(y);
        }
        if (column.size === 0) this.cells.delete(x);
      }
    }
    this.locations.delete(index);
    this.minX = Infinity;
  }
  trim(count: number) {
    for (let index = count; index < this.total; index++) this.remove(index);
    this.total = count;
  }
  private append(index: number) {
    if (this.marks[index] === this.stamp) return;
    this.marks[index] = this.stamp;
    this.visible[this.count++] = index;
  }
  query(x: number, y: number, w: number, h: number): boolean {
    const minX = Math.floor(x / CELL),
      maxX = Math.floor((x + w) / CELL),
      minY = Math.floor(y / CELL),
      maxY = Math.floor((y + h) / CELL);
    if (minX === this.minX && maxX === this.maxX && minY === this.minY && maxY === this.maxY)
      return false;
    this.minX = minX;
    this.minY = minY;
    this.maxX = maxX;
    this.maxY = maxY;
    if (this.visible.length < this.total) {
      const size = Math.ceil(this.total / 1024) * 1024;
      this.visible = new Uint32Array(size);
      this.marks = new Uint32Array(size);
    }
    this.count = 0;
    this.stamp++;
    if (this.stamp === 0xffffffff) {
      this.marks.fill(0);
      this.stamp = 1;
    }
    if ((maxX - minX + 1) * (maxY - minY + 1) > 10000) {
      this.locations.forEach(this.visitLocation);
    } else {
      for (let cx = minX; cx <= maxX; cx++) {
        const column = this.cells.get(cx);
        if (!column) continue;
        for (let cy = minY; cy <= maxY; cy++) {
          const cell = column.get(cy);
          cell?.forEach(this.visit);
        }
      }
      this.broad.forEach(this.visit);
    }
    // Restore scene paint order after the cell traversal.
    if (this.sorted.buffer !== this.visible.buffer || this.sorted.length !== this.count)
      this.sorted = this.visible.subarray(0, this.count);
    this.sorted.sort();
    this.revision++;
    return true;
  }
}
