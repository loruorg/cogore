import type { PartGauge, PartSpec } from "@cogore/schema";
import { expect, it } from "vitest";
import api from "../../../content/catalog/parts/svc.api.fast.json";
import { createDocument } from "../doc/document";
import { BoardModel } from "../model/board";
import { ROLE } from "./node-state";
import { boardSvg, primitivesSvg } from "./svg";

it("exports fitted chip geometry without changing the live camera or document", () => {
  const model = new BoardModel(createDocument(), new Map([[api.id, api as PartSpec]]));
  const id = model.addPart(api.id, { x: 0, y: 0 });
  model.select([]);
  model.camera.value = { x: 123, y: 456, zoom: 0.2 };
  let writes = 0;
  model.doc.on("update", () => writes++);
  const result = boardSvg(model, 400, 300);
  expect(result.camera).toEqual({ x: 92, y: 84, zoom: 1.5 });
  expect(result.svg).toContain(
    `<rect data-node="${id}" x="0" y="0" width="144" height="88" rx="10" fill="var(--chip)"/>`,
  );
  expect(result.svg).toContain('transform="translate(92 84) scale(1.5)"');
  expect(result.svg).toContain("API server");
  // Without traffic a service shows its size from its props.
  expect(result.svg).toContain("1 vCPU · 1 GB");
  expect(model.camera.peek()).toEqual({ x: 123, y: 456, zoom: 0.2 });
  expect(writes).toBe(0);
  model.destroy();
});

it("refuses a size or a camera that is not finite", () => {
  const model = new BoardModel(createDocument(), new Map([[api.id, api as PartSpec]]));
  const camera = { x: 0, y: 0, zoom: 1 };
  expect(() => boardSvg(model, Number.NaN, 300)).toThrow(RangeError);
  for (const key of ["x", "y", "zoom"] as const)
    expect(() => boardSvg(model, 400, 300, { camera: { ...camera, [key]: Number.NaN } })).toThrow(
      "camera",
    );
  model.destroy();
});

it("escapes player labels and accessible names as data", () => {
  const model = new BoardModel(createDocument(), new Map([[api.id, api as PartSpec]]));
  const id = model.addPart(api.id, { x: 0, y: 0 });
  model.rename(id, '<script>"a"&');
  const { svg } = boardSvg(model, 400, 300, { label: '" onload="bad' });
  expect(svg).not.toContain("<script>");
  expect(svg).not.toContain(' onload="bad');
  expect(svg).toContain("&lt;script&gt;&quot;a&quot;&amp;");
  // A long name is shortened inside its package, never drawn past the package edge.
  model.rename(id, '</text><script>alert("bad")</script> & text');
  const long = boardSvg(model, 400, 300).svg;
  expect(long).not.toContain("<script>");
  expect(long).toContain("&lt;/text&gt;");
  expect(long).toContain("\u2026");
  expect(svg).toContain('aria-label="&quot; onload=&quot;bad"');
  model.destroy();
});

it("keeps path closure, line width and cut pattern in the static scene", () => {
  expect(
    primitivesSvg([
      {
        kind: "path",
        points: [
          { x: 1, y: 2 },
          { x: 30, y: 40 },
        ],
        color: "var(--fail)",
        width: 2,
        dash: [8, 8],
      },
    ]),
  ).toContain(
    'd="M1 2L30 40" fill="none" stroke="var(--fail)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" stroke-dasharray="8 8"',
  );
});

const night = {
  mask: "#050505",
  maskRaised: "#111111",
  silk: "#f2f2f2",
  silkMuted: "#a3a3a3",
  copper: "#6e6e6e",
  copperHot: "#ffffff",
  pad: "#e5e5e5",
  chip: "#141414",
  chipInk: "#f5f5f5",
  signal: "#ffffff",
  ok: "#34d399",
  warn: "#facc15",
  hot: "#ef4444",
  fail: "#8a8a8a",
};

it("exports the final measured heat in a resolved theme before JavaScript runs", () => {
  const model = new BoardModel(createDocument(), new Map([[api.id, api as PartSpec]]));
  const id = model.addPart(api.id, { x: 0, y: 0 });
  const metrics = new Map<string, PartGauge>([
    [id, { cpu: 255, ram: 0, disk: 0, queue: 0, err: 0, state: "saturated" }],
  ]);
  const { svg } = boardSvg(model, 400, 300, { metrics, colors: night });
  // The measured meter is full and hot.
  expect(svg).toContain('stroke="#ef4444" stroke-width="4"');
  // The body keeps its color, so its text stays readable. The outline and a halo turn hot.
  expect(svg).toContain(
    `<rect data-node="${id}" x="0" y="0" width="144" height="88" rx="10" fill="#141414"/>`,
  );
  expect(svg).toContain('stroke="rgb(239 68 68)"');
  expect(svg).toMatch(/fill="#ef4444" opacity="0.7" style="filter:blur\(14px\)"/);
  expect(svg).toContain('fill="#f5f5f5" font-family=');
  expect(svg).not.toContain("NaN");
  expect(() => boardSvg(model, 400, 300, { metrics })).toThrow("resolved six-digit RGB colors");
  model.destroy();
});

it("static heat uses its end value and requires a resolved palette", () => {
  const states = { data: new Float32Array(24), slots: 1, revision: 1 };
  states.data.set([0, 1, 1000, 250]);
  states.data[5] = -1;
  const edge = {
    kind: "path" as const,
    points: [
      { x: 0, y: 0 },
      { x: 10, y: 0 },
      { x: 10, y: 10 },
      { x: 0, y: 10 },
    ],
    closed: true,
    radius: 4,
    color: "#ffffff",
    width: 1,
    slot: 0,
    role: ROLE.edge,
  };
  expect(primitivesSvg([edge], night, states)).toContain('stroke="rgb(239 68 68)"');
  expect(() => primitivesSvg([edge], undefined, states)).toThrow("resolved board theme");
  // Without state there is nothing to recolor, and measured-only parts are absent.
  expect(primitivesSvg([edge])).toContain('stroke="#ffffff"');
  expect(
    primitivesSvg([
      { kind: "path", points: [], color: "#fff", width: 4, slot: 0, role: ROLE.meter },
    ]),
  ).toBe("");
  expect(
    primitivesSvg([
      { kind: "path", points: [], color: "#fff", width: 4, slot: 0, role: ROLE.track },
    ]),
  ).toBe("");
});
