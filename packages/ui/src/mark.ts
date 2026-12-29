/** Local coordinates are in a 96 unit square. Angles are in degrees. */
export interface MarkPose {
  x: number;
  y: number;
  roll: number;
  turn: number;
  tilt: number;
  eye: number;
  gaze: number;
  lid: number;
  beak: number;
  wing: number;
  breath: number;
}

export const restPose: Readonly<MarkPose> = {
  x: 0,
  y: 0,
  roll: 0,
  turn: 0,
  tilt: 0,
  eye: 0,
  gaze: 0,
  lid: 0,
  beak: 0,
  wing: 0,
  breath: 0,
};

const radians = Math.PI / 180;
const round = (n: number) => Math.round(n * 1000) / 1000;
const clamp = (x: number) => Math.max(-1, Math.min(1, x));

/** The smaller cut opens the neck and the eye so both survive rasterization. */
export function markFrame(pose: Readonly<MarkPose> = restPose, small = false) {
  const scale = small ? 1 / 6 : 1;
  const gap = small ? 8.5 : 5.5;
  const turn = clamp(pose.turn);
  const hinge = 16 + turn * 3;
  const shoulder = -6;
  const tail = -42;
  const slope = 0.28;
  const bottom = 41;
  const roll = pose.roll * radians;
  const tilt = pose.tilt * radians;
  const flap = pose.wing * radians;
  const point = (x: number, y: number) => {
    const u = 48 + pose.x + x * Math.cos(roll) - y * Math.sin(roll);
    const v = 47 + pose.y + x * Math.sin(roll) + y * Math.cos(roll);
    return `${round(u * scale)} ${round(v * scale)}`;
  };
  // The head turns about the neck. Keep a channel above the rising wing.
  const raise =
    Math.max(0, Math.sin(flap)) * 39 +
    Math.max(0, -Math.sin(tilt)) * 34 +
    Math.max(0, Math.sin(tilt)) * 6;
  const headPoint = (x: number, y: number) => {
    const u = x - 9,
      v = y - shoulder;
    return point(
      9 + turn * 2 + u * Math.cos(tilt) - v * Math.sin(tilt),
      shoulder - gap / 2 - raise - pose.breath + v * Math.cos(tilt) + u * Math.sin(tilt),
    );
  };
  const billTop = -37.35 + 0.27 * (hinge - 16);
  const tip = 44 + turn * 1.5;
  const end = headPoint(tip, 5 + clamp(pose.beak) * 5);
  const seam = headPoint(hinge, shoulder);
  const cap = headPoint(hinge, billTop);
  const billCurve = `Q${headPoint(tip, billTop + 7)} ${end}Q${headPoint(tip - 8, shoulder - 1)} ${seam}`;
  const beak = `M${cap}${billCurve}Z`;
  const cheek = headPoint(-26, shoulder + (hinge + 26) * slope);
  const crown = `M${cheek}L${headPoint(-26, -10)}C${headPoint(-26, -26.02)} ${headPoint(-13.02, -39)} ${headPoint(3, -39)}Q${headPoint(11.5, -39)} ${cap}`;
  // The lid closes around an actual opening. It works on every background.
  const ex = turn * 3 + clamp(pose.eye) * 4,
    ey = -15.5 + clamp(pose.gaze) * 4;
  const radius = small ? 8.7 : 7.5;
  const ry = radius * (1 - 0.88 * Math.max(0, clamp(pose.lid)));
  const arc = `A${round(radius * scale)} ${round(ry * scale)} ${round(pose.roll + pose.tilt)} 0 1 `;
  const eye = `M${headPoint(ex - radius, ey)}${arc}${headPoint(ex + radius, ey)}${arc}${headPoint(ex - radius, ey)}Z`;
  const head = `${crown}${billCurve}Z${eye}`;
  const bodyPoint = (x: number, y: number) =>
    point(x, y + gap / 2 + (pose.breath * (y - bottom)) / 47);
  const wingPoint = (x: number, y: number) =>
    bodyPoint(
      16 + (x - 16) * Math.cos(flap) - (y - shoulder) * Math.sin(flap),
      shoulder + (x - 16) * Math.sin(flap) + (y - shoulder) * Math.cos(flap),
    );
  const root = bodyPoint(16, shoulder);
  const corner = shoulder + (16 - tail) * slope;
  const body = `M${bodyPoint(tail, corner)}L${root}L${bodyPoint(16, 4)}Q${bodyPoint(16, bottom)} ${bodyPoint(-23, bottom)}L${bodyPoint(tail, bottom)}Z`;
  const wing = `M${wingPoint(tail, corner)}L${root}Q${wingPoint(11, bottom)} ${wingPoint(tail, bottom)}Z`;
  const feather = `M${bodyPoint(16, 4)}Q${bodyPoint(16, bottom)} ${bodyPoint(-23, bottom)}L${bodyPoint(-38, bottom)}Q${bodyPoint(8, 35)} ${bodyPoint(16, 4)}Z`;
  return { size: small ? 16 : 96, head, beak, body, wing, feather };
}
export const mark = markFrame();
export const smallMark = markFrame(restPose, true);
