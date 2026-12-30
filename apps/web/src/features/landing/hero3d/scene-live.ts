/**
 * The live hero board (three.js). Loaded with a dynamic import after the first paint, so it
 * is its own chunk. Night and Day each have their own material set; both read the theme
 * tokens, and read them again when the theme changes. Light comes from a small studio
 * environment (soft boxes and strip lights), so black glass and white glass get crisp edge
 * highlights without post-processing.
 */
import { num } from "@cogore/figures/format";
import {
  AdditiveBlending,
  BackSide,
  type Blending,
  BoxGeometry,
  BufferAttribute,
  BufferGeometry,
  CanvasTexture,
  Color,
  DirectionalLight,
  DoubleSide,
  ExtrudeGeometry,
  Group,
  HemisphereLight,
  InstancedMesh,
  type Material,
  Mesh,
  MeshBasicMaterial,
  MeshPhysicalMaterial,
  MeshStandardMaterial,
  NeutralToneMapping,
  NormalBlending,
  Object3D,
  PerspectiveCamera,
  PlaneGeometry,
  PMREMGenerator,
  PointLight,
  Points,
  PointsMaterial,
  Scene,
  Shape,
  Sprite,
  SpriteMaterial,
  SRGBColorSpace,
  type Texture,
  Vector3,
  WebGLRenderer,
} from "three";
import { createPace, onInteraction } from "../pace";
import type { HeroHandle } from "./boot";
import {
  API,
  ASPECT,
  type Block,
  CACHE,
  CACHE_FACE,
  CAMERA,
  cameraPosition,
  chipNames,
  DB,
  DECOR,
  LANES,
  LINK_A,
  LINK_B,
  LOOP,
  labelSize,
  NUMBERS,
  phase,
  pinCount,
  SLAB,
  TAGS,
  TRACE_W,
  USERS,
  VIAS,
} from "./scene";

const TOKENS = [
  "--mask",
  "--mask-sunken",
  "--chip",
  "--chip-ink",
  "--copper",
  "--copper-hot",
  "--signal",
  "--hot",
  "--pad",
  "--primary",
  "--primary-foreground",
] as const;
type Token = (typeof TOKENS)[number];
type Palette = Record<Token, Color>;

/** Every token as a three.js color. A probe element resolves var() and color-mix(). */
function readPalette(): Palette {
  const probe = document.createElement("span");
  probe.style.display = "none";
  document.body.append(probe);
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 1;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  const out = {} as Palette;
  for (const name of TOKENS) {
    probe.style.color = `var(${name}, #808080)`;
    const css = getComputedStyle(probe).color;
    const color = new Color(0x808080);
    if (ctx) {
      ctx.clearRect(0, 0, 1, 1);
      ctx.fillStyle = "#808080";
      ctx.fillStyle = css;
      ctx.fillRect(0, 0, 1, 1);
      const [r = 128, g = 128, b = 128] = ctx.getImageData(0, 0, 1, 1).data;
      color.setRGB(r / 255, g / 255, b / 255, SRGBColorSpace);
    }
    out[name] = color;
  }
  probe.remove();
  return out;
}

/** CSS text for a palette color at an alpha. */
function css(color: Color, alpha = 1) {
  const c = color.clone().convertLinearToSRGB();
  return `rgba(${Math.round(c.r * 255)},${Math.round(c.g * 255)},${Math.round(c.b * 255)},${alpha})`;
}

function roundedShape(w: number, d: number, r: number) {
  const shape = new Shape();
  const x = -w / 2,
    y = -d / 2;
  shape.moveTo(x + r, y);
  shape.lineTo(x + w - r, y);
  shape.quadraticCurveTo(x + w, y, x + w, y + r);
  shape.lineTo(x + w, y + d - r);
  shape.quadraticCurveTo(x + w, y + d, x + w - r, y + d);
  shape.lineTo(x + r, y + d);
  shape.quadraticCurveTo(x, y + d, x, y + d - r);
  shape.lineTo(x, y + r);
  shape.quadraticCurveTo(x, y, x + r, y);
  return shape;
}

/** A rounded block with a small bevel that catches the strip lights: the crisp edge. */
function roundedBlock(w: number, d: number, h: number, r: number, bevel = 0.035) {
  const b = Math.min(bevel, h / 4);
  const geometry = new ExtrudeGeometry(roundedShape(w - b * 2, d - b * 2, Math.max(0.01, r - b)), {
    depth: h - b * 2,
    bevelEnabled: true,
    bevelThickness: b,
    bevelSize: b,
    bevelSegments: 4,
    curveSegments: 10,
  });
  geometry.rotateX(-Math.PI / 2);
  geometry.translate(0, b, 0);
  return geometry;
}

function radialTexture(stops: [number, number][], size = 128) {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size;
  const ctx = canvas.getContext("2d");
  if (ctx) {
    const half = size / 2;
    const g = ctx.createRadialGradient(half, half, 0, half, half, half);
    for (const [at, alpha] of stops) g.addColorStop(at, `rgba(255,255,255,${alpha})`);
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, size, size);
  }
  return new CanvasTexture(canvas);
}

/** A blurred rounded rectangle: the contact shadow of a part. */
function shadowTexture() {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 256;
  const ctx = canvas.getContext("2d");
  if (ctx) {
    // Draw the shape far off the canvas and keep only its blurred shadow.
    ctx.shadowColor = "rgba(255,255,255,1)";
    ctx.shadowBlur = 34;
    ctx.shadowOffsetX = 1000;
    ctx.fillStyle = "#fff";
    ctx.beginPath();
    ctx.roundRect(56 - 1000, 56, 144, 144, 26);
    ctx.fill();
  }
  return new CanvasTexture(canvas);
}

/** The studio: a dark or light room, one large soft box above and two strip lights. */
function studio(dark: boolean) {
  const scene = new Scene();
  const room = new Mesh(
    new BoxGeometry(30, 16, 30),
    new MeshBasicMaterial({ color: dark ? 0x030303 : 0x9a9a9a, side: BackSide }),
  );
  room.position.y = 5;
  scene.add(room);
  const panel = (w: number, h: number, at: [number, number, number], power: number) => {
    const mesh = new Mesh(
      new PlaneGeometry(w, h),
      new MeshBasicMaterial({ color: new Color().setScalar(power), side: DoubleSide }),
    );
    mesh.position.set(...at);
    mesh.lookAt(0, 0, 0);
    scene.add(mesh);
  };
  panel(10, 6, [-1.5, 10, 2.5], dark ? 5.5 : 3.2);
  panel(1.6, 10, [-11, 3.5, 3], dark ? 4 : 2);
  panel(1.6, 10, [11, 3.5, -5], dark ? 2.6 : 1.4);
  panel(14, 1.4, [0, 2.2, 12], dark ? 1.6 : 1.1);
  // Behind the board, high: the top faces of the parts reflect it as a soft sheen.
  panel(16, 7, [2.5, 8, -10], dark ? 0.75 : 0.7);
  return scene;
}

type Phase = "go" | "queue" | "drop";
interface Particle {
  alive: boolean;
  phase: Phase;
  /** 0: the user link, 1: the API to Postgres link. */
  seg: 0 | 1;
  lane: number;
  x: number;
  y: number;
  vy: number;
  dir: 1 | -1;
  /** A read the cache can answer. */
  hit: boolean;
  /** An answer on its way back. */
  answer: boolean;
  wait: number;
  life: number;
  /** Sideways drift of a dropped request. */
  dz: number;
}

const QUEUE_MAX = 6;
const SPAWN = 22;
const SERVE = (SPAWN * NUMBERS.capacity) / NUMBERS.rate;

export function startHero(root: HTMLElement, stage: HTMLElement): HeroHandle | null {
  let renderer: WebGLRenderer;
  try {
    renderer = new WebGLRenderer({ antialias: true, alpha: true, powerPreference: "low-power" });
  } catch {
    return null;
  }
  const canvas = renderer.domElement;
  canvas.className = "hero-board-canvas";
  canvas.setAttribute("aria-hidden", "true");
  renderer.setPixelRatio(Math.min(devicePixelRatio || 1, 2));
  renderer.outputColorSpace = SRGBColorSpace;
  renderer.toneMapping = NeutralToneMapping;
  renderer.setClearColor(0x000000, 0);
  stage.append(canvas);

  const words = {
    users: root.dataset.users ?? "Users",
    reads: root.dataset.reads ?? "{used} / {limit} reads/s",
    ok: root.dataset.ok ?? "",
    hot: root.dataset.hot ?? "",
    locale: root.dataset.locale ?? "en",
  };
  const names = chipNames(words.users);
  const tags = {
    users: root.querySelector<HTMLElement>('[data-hero-tag="users"]'),
    db: root.querySelector<HTMLElement>('[data-hero-tag="db"]'),
    goal: root.querySelector<HTMLElement>('[data-hero-tag="goal"]'),
  };
  const readsText = root.querySelector<HTMLElement>("[data-hero-reads]");
  const goalText = root.querySelector<HTMLElement>("[data-hero-goal-value]");
  // The server state of the readouts, to put back when the live board stops.
  const saved = {
    styles: Object.values(tags).map((tag) => tag?.getAttribute("style") ?? ""),
    reads: readsText?.textContent ?? "",
    goal: goalText?.textContent ?? "",
  };

  const scene = new Scene();
  const pmrem = new PMREMGenerator(renderer);
  const envMaps = new Map<boolean, Texture>();
  const environment = (dark: boolean) => {
    let map = envMaps.get(dark);
    if (!map) {
      const room = studio(dark);
      map = pmrem.fromScene(room, 0.015).texture;
      room.traverse((object) => {
        const mesh = object as Mesh;
        mesh.geometry?.dispose();
        (mesh.material as Material | undefined)?.dispose();
      });
      envMaps.set(dark, map);
    }
    return map;
  };
  const camera = new PerspectiveCamera(CAMERA.fov, ASPECT, 0.5, 80);

  const textures: Texture[] = [];
  const track = <T extends Texture>(t: T) => {
    textures.push(t);
    t.colorSpace = SRGBColorSpace;
    return t;
  };
  const dotSoft = track(
    radialTexture([
      [0, 1],
      [0.14, 1],
      [0.24, 0.5],
      [0.5, 0.1],
      [1, 0],
    ]),
  );
  const dotCrisp = track(
    radialTexture([
      [0, 1],
      [0.2, 1],
      [0.28, 0.35],
      [0.55, 0.05],
      [1, 0],
    ]),
  );
  const glowTex = track(
    radialTexture([
      [0, 0.9],
      [0.35, 0.4],
      [1, 0],
    ]),
  );
  const ringTex = track(
    radialTexture([
      [0, 0],
      [0.66, 0],
      [0.8, 0.9],
      [0.9, 0.2],
      [1, 0],
    ]),
  );
  const shadowTex = track(shadowTexture());

  const hemi = new HemisphereLight(0xffffff, 0x000000, 0.25);
  const key = new DirectionalLight(0xffffff, 1.2);
  key.position.set(-5, 10, 6);
  const heatLight = new PointLight(0xffffff, 0, 6, 1.4);
  heatLight.position.set(DB.x, 1.1, DB.z + 0.4);
  scene.add(hemi, key, heatLight);

  // Materials. Colors come from tokens in applyPalette().
  const slabMat = new MeshPhysicalMaterial({ roughness: 0.62, clearcoat: 0.3 });
  const artMat = new MeshBasicMaterial({ transparent: true, depthWrite: false });
  const chipMat = new MeshPhysicalMaterial({ clearcoat: 1 });
  const dbMat = new MeshPhysicalMaterial({ clearcoat: 1 });
  const cacheMat = new MeshPhysicalMaterial({ clearcoat: 1, transparent: true });
  const usersMat = new MeshPhysicalMaterial({ roughness: 0.42, clearcoat: 0.5 });
  const pinMat = new MeshStandardMaterial({ metalness: 1, roughness: 0.3 });
  const padMat = new MeshStandardMaterial({ metalness: 1, roughness: 0.32 });
  const traceMats = [0, 1, 2].map(
    () => new MeshStandardMaterial({ metalness: 0.7, roughness: 0.4 }),
  ) as [MeshStandardMaterial, MeshStandardMaterial, MeshStandardMaterial];
  const contactMat = new MeshBasicMaterial({
    map: shadowTex,
    color: 0x000000,
    transparent: true,
    depthWrite: false,
    polygonOffset: true,
    polygonOffsetFactor: -2,
  });
  const cacheContactMat = contactMat.clone();
  const floorMat = new MeshBasicMaterial({
    map: shadowTex,
    transparent: true,
    depthWrite: false,
  });
  const sprite = (map: Texture) =>
    new SpriteMaterial({
      map,
      transparent: true,
      depthWrite: false,
      opacity: 0,
      toneMapped: false,
    });
  const heatMat = sprite(glowTex);
  // The halo stands in the middle of the chip. A depth test cuts it with a hard line.
  heatMat.depthTest = false;
  const ringMat = new MeshBasicMaterial({
    map: ringTex,
    transparent: true,
    depthWrite: false,
    opacity: 0,
    toneMapped: false,
  });
  const dotsMat = new PointsMaterial({
    size: 0.34,
    map: dotSoft,
    vertexColors: true,
    transparent: true,
    depthWrite: false,
    toneMapped: false,
  });

  // Board.
  const board = new Group();
  scene.add(board);
  const floor = new Mesh(new PlaneGeometry(SLAB.w * 1.25, SLAB.d * 1.45), floorMat);
  floor.rotation.x = -Math.PI / 2;
  floor.position.set(0.35, -SLAB.h - 0.03, 0.5);
  const slab = new Mesh(roundedBlock(SLAB.w, SLAB.d, SLAB.h, SLAB.r, 0.06), slabMat);
  slab.position.y = -SLAB.h;
  board.add(floor, slab);

  // Board art: test points, frame, footprints, decorative traces and vias.
  const artCanvas = document.createElement("canvas");
  artCanvas.width = 2048;
  artCanvas.height = Math.round((2048 * SLAB.d) / SLAB.w);
  const artTex = track(new CanvasTexture(artCanvas));
  artTex.anisotropy = 8;
  artMat.map = artTex;
  const art = new Mesh(new PlaneGeometry(SLAB.w, SLAB.d), artMat);
  art.rotation.x = -Math.PI / 2;
  art.position.y = 0.002;
  board.add(art);

  const labels = new Map<Block, { canvas: HTMLCanvasElement; mat: MeshBasicMaterial }>();
  function part(b: Block, mat: Material) {
    const group = new Group();
    group.position.set(b.x, 0, b.z);
    group.add(new Mesh(roundedBlock(b.w, b.d, b.h, b.r), mat));
    const c = document.createElement("canvas");
    c.width = Math.round(320 * b.w);
    c.height = Math.round(320 * b.d);
    const lm = new MeshBasicMaterial({
      map: track(new CanvasTexture(c)),
      transparent: true,
      depthWrite: false,
    });
    labels.set(b, { canvas: c, mat: lm });
    const label = new Mesh(new PlaneGeometry(b.w, b.d), lm);
    label.rotation.x = -Math.PI / 2;
    label.position.y = b.h + 0.003;
    group.add(label);
    return group;
  }

  /** Pins along the four sides of a package, as one instanced mesh. */
  const pinGeo = new BoxGeometry(1, 1, 1);
  function pinRows(b: Block, x0 = b.x, z0 = b.z) {
    const count = pinCount(b);
    const mesh = new InstancedMesh(pinGeo, pinMat, count * 4);
    const o = new Object3D();
    let i = 0;
    for (let k = 0; k < count; k++) {
      const s = -b.w / 2 + b.r + ((b.w - 2 * b.r) * (k + 0.5)) / count;
      for (const side of [-1, 1]) {
        o.position.set(x0 + s, 0.025, z0 + side * (b.d / 2 + 0.06));
        o.scale.set(0.075, 0.05, 0.16);
        o.updateMatrix();
        mesh.setMatrixAt(i++, o.matrix);
        o.position.set(x0 + side * (b.w / 2 + 0.06), 0.025, z0 + s);
        o.scale.set(0.16, 0.05, 0.075);
        o.updateMatrix();
        mesh.setMatrixAt(i++, o.matrix);
      }
    }
    return mesh;
  }

  /** A contact shadow plane under a part. */
  const contactGeo = new PlaneGeometry(1, 1);
  function contact(b: Block, mat = contactMat) {
    const mesh = new Mesh(contactGeo, mat);
    mesh.rotation.x = -Math.PI / 2;
    mesh.scale.set(b.w * 1.62, b.d * 1.62, 1);
    mesh.position.set(b.x + 0.12, 0.004, b.z + 0.1);
    return mesh;
  }

  const users = part(USERS, usersMat);
  const api = part(API, chipMat);
  const db = part(DB, dbMat);
  board.add(contact(USERS), contact(API), contact(DB), users, api, db, pinRows(API), pinRows(DB));

  // Live traces: the user link, the API to cache stretch and the cache to Postgres stretch.
  const traceGeo = new BoxGeometry(1, 0.022, TRACE_W);
  const stretches: [number, number, MeshStandardMaterial][] = [
    [LINK_A.from, LINK_A.to, traceMats[0]],
    [LINK_B.from, CACHE_FACE, traceMats[1]],
    [CACHE_FACE, LINK_B.to, traceMats[2]],
  ];
  for (const lane of LANES)
    for (const [from, to, mat] of stretches) {
      const m = new Mesh(traceGeo, mat);
      m.scale.x = to - from;
      m.position.set((from + to) / 2, 0.011, lane);
      board.add(m);
    }
  // The cache footprint: solder pads that wait for the part.
  const pads = pinRows(CACHE);
  pads.material = padMat;
  pads.scale.y = 0.4;
  board.add(pads);

  // Postgres heat: a halo and a warm light.
  const heatHalo = new Sprite(heatMat);
  heatHalo.position.set(DB.x, DB.h + 0.3, DB.z);
  heatHalo.scale.setScalar(5.2);
  board.add(heatHalo);

  // The cache part. Its group origin sits on the board, so a squash presses it down.
  const cache = part(CACHE, cacheMat);
  const cachePins = pinRows(CACHE, 0, 0);
  cache.add(cachePins);
  const cacheLabel = labels.get(CACHE)?.mat;
  const cacheShadow = contact(CACHE, cacheContactMat);
  const ring = new Mesh(new PlaneGeometry(1, 1), ringMat);
  ring.rotation.x = -Math.PI / 2;
  ring.position.set(CACHE.x, 0.03, CACHE.z);
  board.add(cache, cacheShadow, ring);

  // Traffic: one point cloud, a color and an alpha per mark.
  const pool: Particle[] = Array.from({ length: 140 }, () => ({
    alive: false,
    phase: "go" as Phase,
    seg: 0 as 0 | 1,
    lane: 0,
    x: 0,
    y: 0,
    vy: 0,
    dir: 1 as 1 | -1,
    hit: false,
    answer: false,
    wait: 0,
    life: 0,
    dz: 0,
  }));
  const positions = new Float32Array(pool.length * 3);
  const colors = new Float32Array(pool.length * 4);
  const dotsGeo = new BufferGeometry();
  dotsGeo.setAttribute("position", new BufferAttribute(positions, 3));
  dotsGeo.setAttribute("color", new BufferAttribute(colors, 4));
  const dots = new Points(dotsGeo, dotsMat);
  dots.frustumCulled = false;
  board.add(dots);

  let palette = readPalette();
  let dark = true;
  const signal = new Color();
  const hot = new Color();
  const calm = new Color();
  const busy = new Color();

  function drawArt() {
    const ctx = artCanvas.getContext("2d");
    if (!ctx) return;
    const W = artCanvas.width,
      H = artCanvas.height;
    const unit = W / SLAB.w;
    const sx = (x: number) => (x + SLAB.w / 2) * unit;
    const sz = (z: number) => (z + SLAB.d / 2) * unit;
    const ink = palette["--chip-ink"];
    ctx.clearRect(0, 0, W, H);
    // Test points.
    ctx.fillStyle = css(ink, dark ? 0.07 : 0.09);
    for (let x = -SLAB.w / 2 + 0.45; x < SLAB.w / 2 - 0.3; x += 0.4)
      for (let z = -SLAB.d / 2 + 0.45; z < SLAB.d / 2 - 0.3; z += 0.4) {
        ctx.beginPath();
        ctx.arc(sx(x), sz(z), 2.6, 0, Math.PI * 2);
        ctx.fill();
      }
    ctx.strokeStyle = css(ink, dark ? 0.2 : 0.22);
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.roundRect(0.25 * unit, 0.25 * unit, W - 0.5 * unit, H - 0.5 * unit, 0.28 * unit);
    ctx.stroke();
    // Footprints of the parts. The cache footprint is a dashed slot.
    ctx.lineWidth = 2.5;
    for (const b of [USERS, API, DB]) {
      ctx.strokeStyle = css(ink, 0.16);
      ctx.beginPath();
      ctx.roundRect(
        sx(b.x - b.w / 2 - 0.22),
        sz(b.z - b.d / 2 - 0.22),
        (b.w + 0.44) * unit,
        (b.d + 0.44) * unit,
        (b.r + 0.1) * unit,
      );
      ctx.stroke();
    }
    ctx.strokeStyle = css(ink, 0.42);
    ctx.setLineDash([0.12 * unit, 0.09 * unit]);
    ctx.beginPath();
    ctx.roundRect(
      sx(CACHE.x - CACHE.w / 2 - 0.24),
      sz(CACHE.z - CACHE.d / 2 - 0.24),
      (CACHE.w + 0.48) * unit,
      (CACHE.d + 0.48) * unit,
      (CACHE.r + 0.12) * unit,
    );
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.strokeStyle = css(palette["--copper"], dark ? 0.7 : 0.55);
    ctx.lineWidth = TRACE_W * 0.75 * unit;
    for (const line of DECOR) {
      ctx.beginPath();
      for (const [i, [x, z]] of line.entries()) {
        if (i) ctx.lineTo(sx(x), sz(z));
        else ctx.moveTo(sx(x), sz(z));
      }
      ctx.stroke();
    }
    for (const [x, z] of VIAS) {
      ctx.fillStyle = css(palette["--copper"], 0.95);
      ctx.beginPath();
      ctx.arc(sx(x), sz(z), 0.11 * unit, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = css(slabMat.color);
      ctx.beginPath();
      ctx.arc(sx(x), sz(z), 0.045 * unit, 0, Math.PI * 2);
      ctx.fill();
    }
    const font = getComputedStyle(document.body).fontFamily;
    ctx.fillStyle = css(ink, 0.4);
    ctx.font = `600 ${0.2 * unit}px ${font}`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText("COGORE", sx(-4.35), sz(2.62));
    artTex.needsUpdate = true;
  }

  function drawLabels() {
    const font = getComputedStyle(document.body).fontFamily;
    for (const [b, { canvas: c, mat }] of labels) {
      const ctx = c.getContext("2d");
      if (!ctx) continue;
      const ink =
        b === CACHE
          ? palette["--primary-foreground"]
          : b === USERS
            ? new Color(0x0a0a0a)
            : palette["--chip-ink"];
      ctx.clearRect(0, 0, c.width, c.height);
      const unit = c.width / b.w;
      ctx.strokeStyle = css(ink, 0.16);
      ctx.lineWidth = 3;
      ctx.beginPath();
      ctx.roundRect(
        0.07 * unit,
        0.07 * unit,
        c.width - 0.14 * unit,
        c.height - 0.14 * unit,
        Math.max(0.04, b.r - 0.07) * unit,
      );
      ctx.stroke();
      ctx.fillStyle = css(ink, 0.45);
      ctx.beginPath();
      ctx.arc(0.28 * unit, 0.28 * unit, 0.05 * unit, 0, Math.PI * 2);
      ctx.fill();
      const name = names[b.id];
      ctx.fillStyle = css(ink, 0.94);
      ctx.font = `600 ${labelSize(b, name) * unit}px ${font}`;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(name, c.width / 2, c.height / 2);
      if (mat.map) mat.map.needsUpdate = true;
    }
  }

  function applyPalette() {
    palette = readPalette();
    const p = palette;
    const l = p["--mask"];
    dark = 0.2126 * l.r + 0.7152 * l.g + 0.0722 * l.b < 0.2;
    scene.environment = environment(dark);
    renderer.toneMappingExposure = dark ? 1 : 1.12;
    const black = new Color(0x000000);
    const white = new Color(0xffffff);
    // The board: matte, a step off the page ground.
    slabMat.color.copy(p["--mask-sunken"]).lerp(p["--copper"], dark ? 0.1 : 0.14);
    slabMat.roughness = dark ? 0.55 : 0.7;
    slabMat.clearcoat = dark ? 0.12 : 0.3;
    // API and Postgres: black glass by Night, white glass by Day.
    for (const m of [chipMat, dbMat]) {
      m.color.copy(p["--chip"]).lerp(black, dark ? 0.55 : 0);
      m.roughness = dark ? 0.2 : 0.32;
      m.metalness = dark ? 0.1 : 0;
      m.clearcoatRoughness = dark ? 0.04 : 0.12;
    }
    // The cache is the other glass, so it reads as the new part.
    cacheMat.color.copy(p["--primary"]).lerp(dark ? white : black, 0.4);
    cacheMat.roughness = dark ? 0.28 : 0.18;
    cacheMat.clearcoatRoughness = 0.06;
    // Users: light gray ceramic in both themes, the source of the white traffic.
    usersMat.color.copy(p["--copper"]).lerp(white, dark ? 0.55 : 0.45);
    pinMat.color.copy(white).multiplyScalar(dark ? 0.72 : 0.45);
    padMat.color.copy(pinMat.color);
    contactMat.opacity = dark ? 0.9 : 0.3;
    floorMat.color.copy(dark ? white : black);
    floorMat.blending = dark ? AdditiveBlending : NormalBlending;
    floorMat.opacity = dark ? 0.05 : 0.2;
    signal.copy(p["--signal"]);
    hot.copy(p["--hot"]);
    calm.copy(p["--copper"]);
    busy.copy(p["--copper-hot"]);
    heatLight.color.copy(hot);
    heatMat.color.copy(hot);
    ringMat.color.copy(p["--copper-hot"]);
    const glow: Blending = dark ? AdditiveBlending : NormalBlending;
    for (const m of [heatMat, ringMat, dotsMat]) m.blending = glow;
    for (const m of [heatMat, ringMat, dotsMat, floorMat]) m.needsUpdate = true;
    dotsMat.map = dark ? dotSoft : dotCrisp;
    dotsMat.size = dark ? 0.56 : 0.36;
    hemi.intensity = dark ? 0.15 : 0.5;
    key.intensity = dark ? 0.6 : 1.4;
    drawArt();
    drawLabels();
  }
  applyPalette();
  let disposed = false;
  void document.fonts?.ready.then(() => {
    if (!disposed) {
      drawArt();
      drawLabels();
      measure();
      if (!pace.running) render();
    }
  });

  // Size: the canvas fills the stage. The stage keeps the poster ratio.
  function resize() {
    const w = stage.clientWidth,
      h = stage.clientHeight;
    if (!w || !h) return;
    renderer.setSize(w, h, false);
    camera.aspect = w / h;
    camera.updateProjectionMatrix();
  }
  const sizer = new ResizeObserver(() => {
    resize();
    measure();
    if (!pace.running) render();
  });
  sizer.observe(stage);
  resize();

  // Pointer tilt on fine pointers; a slow drift always.
  const fine = matchMedia("(hover: hover) and (pointer: fine)");
  const tilt = { x: 0, y: 0, tx: 0, ty: 0 };
  const onPointer = (event: PointerEvent) => {
    if (!fine.matches) return;
    const box = stage.getBoundingClientRect();
    const clamp = (v: number) => Math.max(-1, Math.min(1, v));
    tilt.tx = clamp((event.clientX - (box.left + box.width / 2)) / (box.width / 2 + 240));
    tilt.ty = clamp((event.clientY - (box.top + box.height / 2)) / (box.height / 2 + 240));
  };
  addEventListener("pointermove", onPointer, { passive: true });

  // Traffic.
  let spawn = 0;
  let serve = 0;
  const queues: Particle[][] = LANES.map(() => []);

  function spawnOne() {
    const p = pool.find((item) => !item.alive);
    if (!p) return;
    Object.assign(p, {
      alive: true,
      phase: "go",
      seg: 0,
      lane: Math.floor(Math.random() * LANES.length),
      x: LINK_A.from,
      y: 0.07,
      vy: 0,
      dir: 1,
      hit: Math.random() < NUMBERS.hit,
      answer: false,
      wait: 0,
      life: 0,
      dz: 0,
    });
  }

  function stepTraffic(dt: number, cacheOn: boolean) {
    spawn -= dt;
    while (spawn <= 0) {
      spawnOne();
      spawn += (0.6 + Math.random() * 0.8) / SPAWN;
    }
    // Postgres serves the head of its queues at its capacity.
    serve += dt * SERVE;
    while (serve >= 1) {
      serve -= 1;
      const lane = queues.map((q, i) => [q.length, i] as const).sort((a, b) => b[0] - a[0])[0];
      const q = lane && lane[0] > 0 ? queues[lane[1]] : undefined;
      const head = q?.shift();
      if (head) {
        head.phase = "go";
        head.answer = true;
        head.dir = -1;
        head.x = LINK_B.to;
      } else serve = Math.min(serve, 0);
    }
    for (const p of pool) {
      if (!p.alive) continue;
      p.life += dt;
      if (p.phase === "drop") {
        p.vy -= 9 * dt;
        p.y += p.vy * dt;
        p.dz += 0.9 * dt;
        if (p.life > 0.9) p.alive = false;
        continue;
      }
      if (p.phase === "queue") continue;
      if (p.wait > 0) {
        p.wait -= dt;
        continue;
      }
      p.x += p.dir * (p.answer ? 3.6 : 3.2) * dt;
      if (p.seg === 0) {
        if (p.dir > 0 && p.x >= LINK_A.to) {
          p.seg = 1;
          p.x = LINK_B.from;
          p.wait = 0.05;
        } else if (p.dir < 0 && p.x <= LINK_A.from) p.alive = false;
      } else if (p.dir > 0) {
        if (cacheOn && p.hit && p.x >= CACHE_FACE) {
          p.dir = -1;
          p.answer = true;
          p.x = CACHE_FACE;
        } else if (p.x >= LINK_B.to) {
          const q = queues[p.lane] ?? [];
          if (q.length < QUEUE_MAX) {
            p.phase = "queue";
            q.push(p);
          } else {
            // Postgres is full: the request fails and falls off the link.
            p.phase = "drop";
            p.life = 0;
            p.vy = 1.6;
            p.x = LINK_B.to - 0.1;
          }
        }
      } else if (p.x <= LINK_B.from) {
        p.seg = 0;
        p.x = LINK_A.to;
        p.wait = 0.05;
      }
    }
  }

  function writeTraffic() {
    for (const [i, p] of pool.entries()) {
      const o = i * 3,
        c = i * 4;
      if (!p.alive || (p.wait > 0 && p.phase === "go")) {
        colors[c + 3] = 0;
        continue;
      }
      let x = p.x;
      let y = p.y;
      if (p.phase === "queue") {
        const at = queues[p.lane]?.indexOf(p) ?? 0;
        x = LINK_B.to - 0.06 - at * 0.15;
        y = 0.07;
      }
      positions[o] = x;
      positions[o + 1] = y;
      positions[o + 2] = (LANES[p.lane] ?? 0) + p.dz;
      const color = p.phase === "drop" ? hot : signal;
      colors[c] = color.r;
      colors[c + 1] = color.g;
      colors[c + 2] = color.b;
      colors[c + 3] =
        p.phase === "drop" ? Math.max(0, 1 - p.life / 0.9) : p.answer ? (dark ? 0.5 : 0.45) : 1;
    }
    (dotsGeo.getAttribute("position") as BufferAttribute).needsUpdate = true;
    (dotsGeo.getAttribute("color") as BufferAttribute).needsUpdate = true;
  }

  // The shaders compile outside the page thread. The poster stays until they are ready.
  let ready = false,
    wanted = true;
  function render() {
    if (!ready) return;
    renderer.render(scene, camera);
  }

  // Readouts over the board.
  const anchor = new Vector3();
  // Tag boxes, read again on resize: width and the anchor share (--ax) from the CSS.
  const boxes = new Map<HTMLElement, { w: number; ax: number }>();
  const measure = () => {
    boxes.clear();
    for (const tag of Object.values(tags)) {
      if (!tag) continue;
      const ax = Number.parseFloat(getComputedStyle(tag).getPropertyValue("--ax"));
      boxes.set(tag, { w: tag.offsetWidth, ax: Number.isFinite(ax) ? ax : 0.5 });
    }
  };
  const place = (tag: HTMLElement | null, point: readonly [number, number, number]) => {
    if (!tag) return;
    anchor.set(point[0], point[1], point[2]).project(camera);
    // Keep the whole tag inside the part of the box that shows, 6 px from each side. On
    // phones the stage is wider than the screen.
    const width = stage.clientWidth;
    const from = Math.max(0, -stage.offsetLeft);
    const to = Math.min(width, from + root.clientWidth);
    const box = boxes.get(tag) ?? { w: 0, ax: 0.5 };
    const x = ((anchor.x + 1) / 2) * width;
    const left = Math.min(to - (1 - box.ax) * box.w - 6, Math.max(from + box.ax * box.w + 6, x));
    tag.style.left = `${((left / width) * 100).toFixed(2)}%`;
    tag.style.top = `${(((1 - anchor.y) / 2) * 100).toFixed(2)}%`;
  };
  const pop = (tag: HTMLElement | null) =>
    tag?.animate([{ scale: "1" }, { scale: "1.06" }, { scale: "1" }], {
      duration: 320,
      easing: "cubic-bezier(0.16, 1, 0.3, 1)",
    });
  let shownReads = -1;
  let dbHot: boolean | null = null;
  let goalOk: boolean | null = null;
  const limit = num(NUMBERS.capacity, words.locale);

  function readouts(reads: number, ok: boolean) {
    place(tags.users, TAGS.users);
    place(tags.db, TAGS.db);
    place(tags.goal, TAGS.goal);
    const rounded = Math.round(reads / 10) * 10;
    if (rounded !== shownReads && readsText && tags.db) {
      shownReads = rounded;
      readsText.textContent = words.reads
        .replace("{used}", num(rounded, words.locale))
        .replace("{limit}", limit);
      boxes.set(tags.db, { ...(boxes.get(tags.db) ?? { ax: 0.5 }), w: tags.db.offsetWidth });
      tags.db.style.setProperty("--load", Math.min(1, rounded / NUMBERS.capacity).toFixed(3));
      const over = rounded > NUMBERS.capacity;
      if (over !== dbHot) {
        if (dbHot !== null) pop(tags.db);
        dbHot = over;
        tags.db.dataset.state = over ? "hot" : "ok";
      }
    }
    if (ok !== goalOk && tags.goal) {
      if (goalOk !== null) pop(tags.goal);
      goalOk = ok;
      tags.goal.dataset.state = ok ? "ok" : "hot";
      if (goalText) goalText.textContent = ok ? words.ok : words.hot;
      boxes.set(tags.goal, { ...(boxes.get(tags.goal) ?? { ax: 0.5 }), w: tags.goal.offsetWidth });
    }
  }

  let story = 0;
  let clock = 0;
  let flowB = 0.14;
  function frame(dt: number) {
    clock += dt;
    story += dt;
    const ph = phase(story);
    stepTraffic(dt, ph.cacheOn);
    writeTraffic();

    cache.position.y = ph.lift;
    cache.scale.set(ph.spread, ph.stretch, ph.spread);
    cacheMat.opacity = ph.cacheAlpha;
    cache.visible = ph.cacheAlpha > 0.01;
    // While the cache fades, its pins would show through the body.
    cachePins.visible = ph.cacheAlpha > 0.98;
    cacheMat.depthWrite = ph.cacheAlpha > 0.98;
    if (cacheLabel) cacheLabel.opacity = ph.cacheAlpha;
    const air = Math.min(1, ph.lift / 3.2);
    cacheContactMat.opacity = contactMat.opacity * ph.cacheAlpha * (1 - air) ** 2;
    cacheShadow.scale.set(CACHE.w * (1.62 + air * 1.2), CACHE.d * (1.62 + air * 1.2), 1);
    ring.scale.setScalar(1.6 + (1 - ph.energize) * 3.4);
    ringMat.opacity = ph.energize * (dark ? 0.9 : 0.5);

    // Busy links get brighter ink. Behind the cache only the misses flow.
    const target = ph.cacheOn ? 1 - NUMBERS.hit : 1;
    flowB += (target - flowB) * (1 - Math.exp(-dt * 3));
    const flows = [1, 1, flowB];
    for (const [i, mat] of traceMats.entries()) {
      const flow = flows[i] ?? 0;
      mat.color.copy(calm).lerp(busy, (dark ? 0.15 : 0.25) + flow * 0.45);
      mat.emissive.copy(busy);
      mat.emissiveIntensity = dark ? 0.08 + flow * 0.32 + (i === 1 ? ph.energize * 0.8 : 0) : 0;
    }

    // Heat above the cool floor, so a cool Postgres keeps its own color.
    const heat = Math.max(0, (ph.heat - 0.1) / 0.9);
    dbMat.emissive.copy(hot);
    dbMat.emissiveIntensity = heat * (dark ? 0.9 : 0.55) * (0.92 + Math.sin(clock * 6) * 0.08);
    heatLight.intensity = heat * (dark ? 7 : 3);
    heatMat.opacity = heat * (dark ? 0.55 : 0.28) * (0.9 + Math.sin(clock * 4.2) * 0.1);

    // Camera: a slow drift, and a small tilt toward the pointer.
    let az = CAMERA.azimuth + Math.sin(clock * 0.21) * 3,
      el = CAMERA.elevation + Math.sin(clock * 0.15) * 1.2;
    if (fine.matches) {
      const k = 1 - Math.exp(-dt * 3.5);
      tilt.x += (tilt.tx - tilt.x) * k;
      tilt.y += (tilt.ty - tilt.y) * k;
      az += tilt.x * 4;
      el -= tilt.y * 2.5;
    }
    const [x, y, z] = cameraPosition(az, el);
    camera.position.set(x, y, z);
    camera.lookAt(...CAMERA.target);
    camera.updateMatrixWorld();
    readouts(ph.reads, ph.goalOk);
    render();
  }

  // The loop runs only while the board is on screen and the tab shows. It rests at the end
  // of a story, where the picture is the same as the poster.
  const pace = createPace((seconds) => {
    const round = Math.floor(story / LOOP);
    frame(seconds);
    return Math.floor(story / LOOP) > round;
  }, LOOP * 1000);
  const quiet = onInteraction(stage, pace.wake);
  function setActive(active: boolean) {
    wanted = active;
    if (!disposed && ready) pace.setActive(active);
  }

  // Theme changes: read the tokens again.
  const schemes = matchMedia("(prefers-color-scheme: dark)");
  const retheme = () => {
    applyPalette();
    if (!pace.running) render();
  };
  const watcher = new MutationObserver(retheme);
  watcher.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
  schemes.addEventListener("change", retheme);
  document.addEventListener("cogore:appearance", retheme);

  const lost = (event: Event) => {
    event.preventDefault();
    setActive(false);
    stage.classList.remove("is-live");
  };
  canvas.addEventListener("webglcontextlost", lost);

  // Warm the traffic, so the first frame already shows flow, then draw story time 0: the
  // same picture as the poster. Then fade the canvas in.
  for (let i = 0; i < 40; i++) stepTraffic(0.03, true);
  void renderer.compileAsync(scene, camera).then(() => {
    if (disposed) return;
    ready = true;
    story = -0.0001;
    frame(0.0001);
    requestAnimationFrame(() => stage.classList.add("is-live"));
    setActive(wanted);
  });

  return {
    setActive,
    dispose() {
      if (disposed) return;
      setActive(false);
      disposed = true;
      quiet();
      sizer.disconnect();
      watcher.disconnect();
      schemes.removeEventListener("change", retheme);
      document.removeEventListener("cogore:appearance", retheme);
      removeEventListener("pointermove", onPointer);
      canvas.removeEventListener("webglcontextlost", lost);
      stage.classList.remove("is-live");
      // Put the readouts back to the end state of the poster.
      for (const [i, tag] of Object.values(tags).entries()) {
        if (!tag) continue;
        tag.setAttribute("style", saved.styles[i] ?? "");
        tag.dataset.state = "ok";
      }
      if (readsText) readsText.textContent = saved.reads;
      if (goalText) goalText.textContent = saved.goal;
      scene.traverse((object) => {
        const mesh = object as Mesh;
        mesh.geometry?.dispose();
        const material = mesh.material as Material | Material[] | undefined;
        for (const m of Array.isArray(material) ? material : material ? [material] : [])
          m.dispose();
      });
      for (const t of textures) t.dispose();
      for (const map of envMaps.values()) map.dispose();
      pmrem.dispose();
      renderer.dispose();
      renderer.forceContextLoss();
      canvas.remove();
    },
  };
}
