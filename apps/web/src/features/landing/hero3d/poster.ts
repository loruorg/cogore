/**
 * Build only. The static picture of the hero board: the end state of the story (the cache on
 * the link, Postgres cool). It uses the camera of the live scene, so the canvas replaces it
 * in the same box with little visible change. Colors are theme tokens (landing.css).
 */
import {
  API,
  type Block,
  CACHE,
  CACHE_FACE,
  cameraPosition,
  chipNames,
  DB,
  DECOR,
  LANES,
  LINK_A,
  LINK_B,
  labelSize,
  POSTER_H,
  POSTER_W,
  pinCount,
  projector,
  roundedOutline,
  SLAB,
  TRACE_W,
  USERS,
  type Vec3,
  VIAS,
} from "./scene";

const project = projector();
const escapeXml = (text: string) =>
  text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const f = (n: number) => n.toFixed(1);
const pts = (list: [number, number][]) => list.map(([x, y]) => `${f(x)},${f(y)}`).join(" ");
/** Light comes from the upper left and the front. */
const LIGHT: [number, number] = [-0.55, 0.83];

/** Screen area sign: positive when the polygon faces the camera. */
function facing(list: [number, number][]) {
  let a = 0;
  for (let i = 0; i < list.length; i++) {
    const [x1, y1] = list[i] as [number, number];
    const [x2, y2] = list[(i + 1) % list.length] as [number, number];
    a += x1 * y2 - x2 * y1;
  }
  return a > 0;
}

/** A rounded prism: visible side faces in three tones, then the top. */
function prism(outline: [number, number][], y0: number, y1: number, tone: string): string {
  const parts: string[] = [];
  for (let i = 0; i < outline.length; i++) {
    const a = outline[i] as [number, number];
    const b = outline[(i + 1) % outline.length] as [number, number];
    const quad = [
      project([a[0], y0, a[1]]),
      project([b[0], y0, b[1]]),
      project([b[0], y1, b[1]]),
      project([a[0], y1, a[1]]),
    ];
    if (!facing(quad)) continue;
    // Outward normal of the edge in xz.
    const nx = b[1] - a[1],
      nz = -(b[0] - a[0]);
    const nl = Math.hypot(nx, nz) || 1;
    const lit = (nx / nl) * LIGHT[0] + (nz / nl) * LIGHT[1];
    const shade = lit > 0.35 ? "l" : lit > -0.35 ? "m" : "d";
    parts.push(`<polygon class="${tone}-side h3-${shade}" points="${pts(quad)}"/>`);
  }
  const top = outline.map(([x, z]) => project([x, y1, z]));
  parts.push(`<polygon class="${tone}-top" points="${pts(top)}"/>`);
  return parts.join("");
}

/** The affine map of a horizontal plane at height y: board x and z to poster pixels. */
function planeMatrix(x: number, y: number, z: number) {
  const o = project([x, y, z]);
  const ex = project([x + 1, y, z]);
  const ez = project([x, y, z + 1]);
  return [ex[0] - o[0], ex[1] - o[1], ez[0] - o[0], ez[1] - o[1], o[0], o[1]]
    .map((n) => n.toFixed(3))
    .join(" ");
}

/** Text lying on a horizontal plane. */
function flatText(text: string, x: number, y: number, z: number, size: number, cls: string) {
  return `<text class="${cls}" transform="matrix(${planeMatrix(x, y, z)})" font-size="${size}" text-anchor="middle" dominant-baseline="central">${escapeXml(text)}</text>`;
}

/** A flat ribbon along a polyline at height y. */
function ribbon(
  points: readonly (readonly [number, number])[],
  width: number,
  y: number,
  cls: string,
) {
  const out: string[] = [];
  for (let i = 0; i < points.length - 1; i++) {
    const [ax, az] = points[i] as [number, number];
    const [bx, bz] = points[i + 1] as [number, number];
    const len = Math.hypot(bx - ax, bz - az) || 1;
    const nx = (-(bz - az) / len) * (width / 2),
      nz = ((bx - ax) / len) * (width / 2);
    // Extend each segment by half the width so joints meet.
    const ux = ((bx - ax) / len) * (width / 2),
      uz = ((bz - az) / len) * (width / 2);
    const quad = [
      project([ax - ux + nx, y, az - uz + nz]),
      project([bx + ux + nx, y, bz + uz + nz]),
      project([bx + ux - nx, y, bz + uz - nz]),
      project([ax - ux - nx, y, az - uz - nz]),
    ];
    out.push(`<polygon class="${cls}" points="${pts(quad)}"/>`);
  }
  return out.join("");
}

function disc(x: number, z: number, r: number, y: number, cls: string) {
  const ring: [number, number][] = [];
  for (let i = 0; i < 14; i++) {
    const a = (i / 14) * Math.PI * 2;
    ring.push(project([x + r * Math.cos(a), y, z + r * Math.sin(a)]));
  }
  return `<polygon class="${cls}" points="${pts(ring)}"/>`;
}

/** Pins on the four sides of a chip package. */
function pins(b: Block) {
  const out: string[] = [];
  const count = pinCount(b);
  const len = 0.16,
    width = 0.075,
    y = 0.02;
  for (let i = 0; i < count; i++) {
    const s = -b.w / 2 + b.r + ((b.w - 2 * b.r) * (i + 0.5)) / count;
    for (const side of [-1, 1]) {
      const z = b.z + side * (b.d / 2 + len / 2 - 0.02);
      out.push(
        ribbon(
          [
            [b.x + s, z - len / 2],
            [b.x + s, z + len / 2],
          ],
          width,
          y,
          "h3-pin",
        ),
      );
      const x = b.x + side * (b.w / 2 + len / 2 - 0.02);
      out.push(
        ribbon(
          [
            [x - len / 2, b.z + s],
            [x + len / 2, b.z + s],
          ],
          width,
          y,
          "h3-pin",
        ),
      );
    }
  }
  return out.join("");
}

/** A soft contact shadow: the footprint, a bit larger, pushed away from the light. */
function contact(b: Block, grow = 0.18) {
  const outline = roundedOutline(b.x + 0.12, b.z + 0.1, b.w + grow, b.d + grow, b.r + 0.1, 3);
  return `<polygon class="h3-contact" points="${pts(outline.map(([x, z]) => project([x, 0.004, z])))}"/>`;
}

/** A traffic mark with a soft glow. */
function pulse(p: Vec3, cls = "") {
  const [x, y] = project(p);
  return `<circle class="h3-pulse-glow${cls}" cx="${f(x)}" cy="${f(y)}" r="15"/><circle class="h3-pulse${cls}" cx="${f(x)}" cy="${f(y)}" r="5.2"/>`;
}

export interface PosterWords {
  /** The accessible description of the picture. */
  alt: string;
  /** The silkscreen name of the client part. */
  users: string;
}

export function posterSvg(words: PosterWords): string {
  const names = chipNames(words.users);
  const parts: string[] = [];
  // Soft floor shadow under the slab.
  const floor = roundedOutline(0.3, 0.45, SLAB.w + 0.5, SLAB.d + 0.4, SLAB.r + 0.3, 6).map(
    ([x, z]) => project([x, -SLAB.h - 0.02, z]),
  );
  parts.push(`<polygon class="h3-floor" points="${pts(floor)}"/>`);
  parts.push(prism(roundedOutline(0, 0, SLAB.w, SLAB.d, SLAB.r, 6), -SLAB.h, 0, "h3-slab"));
  // Silkscreen: a test point grid, the frame and the marks.
  const inner = roundedOutline(0, 0, SLAB.w - 0.5, SLAB.d - 0.5, 0.28, 4).map(([x, z]) =>
    project([x, 0.002, z]),
  );
  parts.push(`<polygon class="h3-grid" points="${pts(inner)}"/>`);
  parts.push(`<polygon class="h3-silk-line" points="${pts(inner)}"/>`);
  parts.push(flatText("COGORE", -4.35, 0.003, 2.62, 0.2, "h3-silk"));
  for (const line of DECOR) parts.push(ribbon(line, TRACE_W * 0.75, 0.004, "h3-trace-idle"));
  for (const [x, z] of VIAS) {
    parts.push(disc(x, z, 0.11, 0.006, "h3-via"));
    parts.push(disc(x, z, 0.045, 0.007, "h3-via-hole"));
  }
  // The links: busy up to the cache, quiet behind it.
  for (const lane of LANES) {
    parts.push(
      ribbon(
        [
          [LINK_A.from, lane],
          [LINK_A.to, lane],
        ],
        TRACE_W,
        0.006,
        "h3-trace-live",
      ),
      ribbon(
        [
          [LINK_B.from, lane],
          [CACHE_FACE, lane],
        ],
        TRACE_W,
        0.006,
        "h3-trace-live",
      ),
      ribbon(
        [
          [CACHE.x + CACHE.w / 2, lane],
          [LINK_B.to, lane],
        ],
        TRACE_W,
        0.006,
        "h3-trace-calm",
      ),
    );
  }
  for (const b of [USERS, API, CACHE, DB]) parts.push(contact(b));
  parts.push(pins(API), pins(DB), pins(CACHE));
  // Far blocks first, so near ones cover them.
  const eye = cameraPosition();
  const far = (b: Block) => -Math.hypot(b.x - eye[0], b.z - eye[2]);
  const tones: Record<Block["id"], string> = {
    users: "h3-users",
    api: "h3-chip",
    cache: "h3-cache",
    db: "h3-chip",
  };
  for (const b of [USERS, API, CACHE, DB].sort((a, c) => far(a) - far(c))) {
    parts.push(prism(roundedOutline(b.x, b.z, b.w, b.d, b.r), 0, b.h, tones[b.id]));
    const top = roundedOutline(b.x, b.z, b.w - 0.14, b.d - 0.14, Math.max(0.04, b.r - 0.07));
    parts.push(
      `<polygon class="${tones[b.id]}-rim" points="${pts(top.map(([x, z]) => project([x, b.h + 0.002, z])))}"/>`,
    );
    const name = names[b.id];
    parts.push(
      flatText(name, b.x, b.h + 0.003, b.z, labelSize(b, name), `${tones[b.id]}-label h3-label`),
    );
    parts.push(disc(b.x - b.w / 2 + 0.28, b.z - b.d / 2 + 0.28, 0.05, b.h + 0.003, "h3-dot"));
  }
  // Requests on the user link; most turn back at the cache, a few go on to Postgres.
  parts.push(
    pulse([-3.25, 0.05, LANES[0]]),
    pulse([-2.95, 0.05, LANES[2]]),
    pulse([-0.45, 0.05, LANES[1]]),
    pulse([-0.05, 0.05, LANES[0]], " h3-back"),
    pulse([0.12, 0.05, LANES[2]]),
    pulse([2.05, 0.05, LANES[1]]),
  );
  const [ox, oy] = project([0, 0, 0]);
  return (
    `<svg class="h3-poster" viewBox="0 0 ${POSTER_W} ${f(POSTER_H)}" role="img" aria-label="${escapeXml(words.alt)}" xmlns="http://www.w3.org/2000/svg">` +
    `<defs><filter id="h3-soft" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="10"/></filter>` +
    `<filter id="h3-softer" x="-20%" y="-30%" width="140%" height="160%"><feGaussianBlur stdDeviation="28"/></filter>` +
    `<pattern id="h3-dots" width="0.4" height="0.4" patternUnits="userSpaceOnUse" patternTransform="matrix(${planeMatrix(0, 0.002, 0)})"><circle class="h3-dot-grid" cx="0.2" cy="0.2" r="0.018"/></pattern>` +
    `<radialGradient id="h3-sheen" cx="${f(ox)}" cy="${f(oy - 120)}" r="${f(POSTER_W * 0.42)}" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="white" stop-opacity="0.07"/><stop offset="1" stop-color="white" stop-opacity="0"/></radialGradient></defs>` +
    `${parts.join("")}</svg>`
  );
}
