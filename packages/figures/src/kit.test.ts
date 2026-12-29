import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { camera, cameraData, cameraFrom, depth, fitCamera, project, screenAxis } from "./iso";
import { order, Scene } from "./scene";
import { chamfer, circle, prism, sideTone } from "./solid";
import { pathOf, pointsOf } from "./svg";

const cam = camera({ scale: 1, origin: [0, 0] });

describe("projection", () => {
  it("puts the world origin on the camera origin", () => {
    expect(project(camera({ origin: [12, 34] }), [0, 0, 0])).toEqual([12, 34]);
  });

  it("draws +x to the lower right, +y to the lower left and +z up at azimuth 45", () => {
    const [xx, xy] = screenAxis(cam, [1, 0, 0]);
    const [yx, yy] = screenAxis(cam, [0, 1, 0]);
    const [zx, zy] = screenAxis(cam, [0, 0, 1]);
    expect(xx).toBeGreaterThan(0);
    expect(xy).toBeGreaterThan(0);
    expect(yx).toBeLessThan(0);
    expect(yy).toBeGreaterThan(0);
    expect(zx).toBeCloseTo(0);
    expect(zy).toBeCloseTo(-Math.cos(Math.PI / 6));
    // Floor axes are foreshortened by the elevation: half as tall as wide at 30 degrees.
    expect(xy / xx).toBeCloseTo(Math.sin(Math.PI / 6));
  });

  it("measures depth toward the viewer", () => {
    expect(depth(cam, [10, 10, 0])).toBeGreaterThan(depth(cam, [0, 0, 0]));
    expect(depth(cam, [0, 0, 10])).toBeGreaterThan(depth(cam, [0, 0, 0]));
    expect(depth(cam, [-10, 0, 0])).toBeLessThan(depth(cam, [0, 0, 0]));
  });

  it("fits points inside the view box with the padding", () => {
    const points = [
      [0, 0, 0],
      [100, 0, 0],
      [0, 60, 0],
      [100, 60, 30],
    ] as const;
    const fitted = fitCamera(points, 400, 300, { pad: 20 });
    for (const point of points) {
      const [x, y] = project(fitted, point);
      expect(x).toBeGreaterThanOrEqual(20 - 1e-6);
      expect(x).toBeLessThanOrEqual(380 + 1e-6);
      expect(y).toBeGreaterThanOrEqual(20 - 1e-6);
      expect(y).toBeLessThanOrEqual(280 + 1e-6);
    }
  });

  it("round-trips the camera through its data attribute", () => {
    const fitted = fitCamera(
      [
        [0, 0, 0],
        [50, 50, 20],
      ],
      300,
      200,
    );
    const back = cameraFrom(cameraData(fitted));
    const [x, y] = project(back, [20, 30, 5]);
    const [ex, ey] = project(fitted, [20, 30, 5]);
    expect(x).toBeCloseTo(ex, 2);
    expect(y).toBeCloseTo(ey, 2);
  });
});

describe("solids and shading", () => {
  it("shows the top and the two near sides of a box, the left side lighter", () => {
    const box = prism(cam, chamfer(0, 0, 10, 10), 0, 5);
    const sides = box.faces.filter((face) => face.tone !== "top");
    expect(sides).toHaveLength(2);
    expect(box.faces.at(-1)?.tone).toBe("top");
    const tones = sides.map((face) => face.tone as number).sort();
    expect(tones[0]).toBeLessThan(tones[1] as number);
  });

  it("shows three sides of a chamfered package", () => {
    const chip = prism(cam, chamfer(0, 0, 20, 20, 3), 0, 3);
    expect(chip.faces.filter((face) => face.tone !== "top")).toHaveLength(3);
  });

  it("draws a round part as tone bands with one outline", () => {
    const can = prism(cam, circle(0, 0, 5, 18), 0, 8);
    expect(can.faces.at(-1)?.tone).toBe("outline");
    expect(can.faces.filter((face) => face.bare).length).toBeGreaterThan(1);
    expect(can.faces.filter((face) => face.bare).length).toBeLessThanOrEqual(4);
  });

  it("buckets light into four side tones", () => {
    expect([sideTone(0.9), sideTone(0), sideTone(-0.6), sideTone(-0.95)]).toEqual([0, 1, 2, 3]);
  });

  it("keeps the same winding for any input order", () => {
    const a = prism(cam, chamfer(0, 0, 10, 4), 0, 2);
    const b = prism(cam, [...chamfer(0, 0, 10, 4)].reverse(), 0, 2);
    expect(a.faces.map((face) => face.tone)).toEqual(b.faces.map((face) => face.tone));
  });
});

describe("paint order", () => {
  const paint = (scene: Scene) => order(scene.cam, scene.items).map((item) => item.svg);

  it("paints a part after the board it stands on", () => {
    const scene = new Scene(cam);
    scene.solid(chamfer(0, 0, 10, 10), 2, 3, { material: "chip", attrs: { id: "chip" } });
    scene.solid(chamfer(-20, -20, 60, 60), 0, 2, { material: "board", attrs: { id: "board" } });
    const svg = paint(scene).join("");
    expect(svg.indexOf('id="board"')).toBeLessThan(svg.indexOf('id="chip"'));
  });

  it("paints the nearer of two neighbors last", () => {
    const scene = new Scene(cam);
    scene.solid(chamfer(10, 10, 10, 10), 0, 30, { material: "chip", attrs: { id: "near" } });
    scene.solid(chamfer(0, 0, 10, 10), 0, 30, { material: "chip", attrs: { id: "far" } });
    const svg = paint(scene).join("");
    expect(svg.indexOf('id="far"')).toBeLessThan(svg.indexOf('id="near"'));
  });

  it("paints a higher layer after every lower one", () => {
    const scene = new Scene(cam);
    scene.push({ x0: 0, x1: 1, y0: 0, y1: 1, z0: 0, z1: 1 }, "<g id=air></g>", 1);
    scene.solid(chamfer(0, 0, 10, 10), 0, 30, { material: "chip", attrs: { id: "tall" } });
    expect(paint(scene).at(-1)).toContain("air");
  });

  it("finishes even when three long parts overlap in a cycle", () => {
    const scene = new Scene(cam);
    scene.solid(chamfer(0, 0, 40, 4), 0, 2, { material: "metal" });
    scene.solid(chamfer(36, 0, 4, 40), 1, 2, { material: "metal" });
    scene.solid(chamfer(0, 36, 40, 4), 2, 2, { material: "metal" });
    expect(paint(scene)).toHaveLength(3);
  });

  it("groups the solids of a part", () => {
    const scene = new Scene(cam);
    scene.part({ "data-k": "db" }, (part) => {
      part.solid(chamfer(0, 0, 10, 10), 0, 2, { material: "chip" });
      part.solid(chamfer(2, 2, 6, 6), 2, 1, { material: "metal" });
    });
    const svg = scene.render();
    expect(svg.startsWith('<g data-k="db">')).toBe(true);
    expect(svg.indexOf("m-chip")).toBeLessThan(svg.indexOf("m-metal"));
  });
});

describe("paths", () => {
  it("writes compact relative paths that read back to the same points", () => {
    const points: [number, number][] = [
      [10.04, 20],
      [15.5, 18.25],
      [3, -4.4],
    ];
    const d = pathOf(points, true);
    expect(d).toMatch(/^M10 20l/);
    expect(d.endsWith("z")).toBe(true);
    const back = pointsOf(d);
    // Points snap to a quarter unit.
    expect(Math.abs((back[1]?.[0] ?? 0) - 15.5)).toBeLessThanOrEqual(0.125);
    expect(Math.abs((back[2]?.[1] ?? 0) + 4.4)).toBeLessThanOrEqual(0.125);
  });
});

describe("tone CSS", () => {
  const css = readFileSync(new URL("./figures.css", import.meta.url), "utf8");

  it("takes every color from theme tokens", () => {
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b/i);
    expect(css).not.toMatch(/\brgb\(|\bhsl\(|\bwhite\b|\bblack\b/);
  });

  it("has no light effects", () => {
    expect(css).not.toMatch(/blur|drop-shadow|box-shadow|gradient|glow|filter/i);
  });

  it("gives every material a base from a token", () => {
    for (const material of [
      "board",
      "plate",
      "metal",
      "sink",
      "pad",
      "copper",
      "chip",
      "die",
      "plastic",
    ])
      expect(css).toMatch(new RegExp(`\\.m-${material} \\{\\n  --b: [^;]*var\\(--`));
  });
});

describe("path grammar", () => {
  it("never joins two numbers into one", () => {
    // 0 then .5 must not read as 0.5; -1 then .25 must not read as -1.25.
    const d = pathOf([
      [0, 0],
      [0, 0.5],
      [-1, 0.75],
      [-0.5, 1.5],
    ]);
    const back = pointsOf(d);
    expect(back).toEqual([
      [0, 0],
      [0, 0.5],
      [-1, 0.75],
      [-0.5, 1.5],
    ]);
    expect(d).not.toMatch(/l-?\d+\.\d+\.\d/);
  });
});
