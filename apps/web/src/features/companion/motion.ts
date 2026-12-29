import { type MarkPose, restPose } from "@cogore/ui";

export type CompanionState =
  | "idle"
  | "think"
  | "right"
  | "wrong"
  | "combo"
  | "win"
  | "streak"
  | "sleep"
  | "wave";
export type Motion = CompanionState | "arrive" | "hop";
export const duration: Record<Motion, number> = {
  idle: 1.54,
  think: 1.52,
  right: 0.84,
  wrong: 0.97,
  combo: 1.14,
  win: 1.38,
  streak: 1.48,
  sleep: 1.56,
  wave: 1.18,
  arrive: 0.84,
  hop: 0.66,
};

export function ease(t: number) {
  const u = Math.max(0, Math.min(1, t));
  return u * u * (3 - 2 * u);
}

function hold(t: number, a: number, b: number, c: number, d: number) {
  return ease((t - a) / (b - a)) * ease((d - t) / (d - c));
}

// Free flight between two contacts. The duration scales with the square root of height.
function flight(t: number, start: number, span: number) {
  const s = t - start;
  return s <= 0 || s >= span ? 0 : 340 * s * (span - s);
}

function spring(t: number) {
  return t <= 0 ? 0 : Math.sin(t * 29) * Math.exp(-10 * t);
}

export function blinkLid(t: number) {
  return hold(t, 0, 0.057, 0.082, 0.165);
}

export function sample(state: Motion, t: number): Readonly<MarkPose> {
  const end = duration[state];
  if (t <= 0 || t >= end) return restPose;
  const p = { ...restPose };
  const pulse = (a: number, b: number, c: number, d: number) => hold(t, a, b, c, d);
  const blink = (at: number) => blinkLid(t - at);
  const hop = (start: number, span: number) => {
    const lift = flight(t, start, span);
    const impact = t - start - span;
    const bend = pulse(start - 0.115, start - 0.035, start, start + 0.08);
    const squash = spring(impact);
    p.y -= lift;
    p.breath += lift * 0.07 - 3.2 * bend - 6 * squash;
    p.tilt += 5 * bend - lift * 0.32 + 8 * spring(impact - 0.025);
    p.wing += lift * 0.54 + 5 * spring(impact - 0.055);
  };
  switch (state) {
    case "idle":
      p.breath = 1.65 * Math.sin((Math.PI * t) / end) ** 2;
      p.lid = blink(0.91);
      break;
    case "think": {
      const left = pulse(0.06, 0.34, 0.55, 0.78),
        right = pulse(0.6, 0.92, 1.16, 1.48);
      p.turn = right - left;
      p.eye = pulse(0.52, 0.72, 1.08, 1.36) - pulse(0, 0.18, 0.44, 0.63);
      p.gaze = -0.85 * pulse(0.02, 0.26, 1.05, 1.37);
      p.tilt = -11 * left + 7 * right + 4 * spring(t - 0.9);
      p.lid = blink(0.53);
      p.breath = 1.8 * Math.sin((Math.PI * t) / end) ** 2;
      break;
    }
    case "right":
      hop(0.14, 0.31);
      p.tilt += 11 * pulse(0.34, 0.475, 0.49, 0.68);
      p.beak = pulse(0.08, 0.19, 0.3, 0.435);
      p.lid = blink(0.375);
      break;
    case "wrong": {
      const recoil = pulse(0, 0.13, 0.19, 0.61);
      p.x = -4 * recoil + 5 * spring(t - 0.18);
      p.turn = -0.95 * recoil + 1.55 * spring(t - 0.17);
      p.roll = -9 * recoil;
      p.eye = -pulse(0, 0.09, 0.22, 0.52);
      p.tilt = 6 * recoil + 8 * spring(t - 0.235);
      p.lid = pulse(0.025, 0.13, 0.35, 0.53);
      p.beak = -0.65 * recoil;
      p.breath = -4.5 * recoil + 2 * spring(t - 0.46);
      break;
    }
    case "combo":
      hop(0.12, 0.26);
      hop(0.46, 0.405);
      p.roll = -7 * pulse(0.07, 0.21, 0.27, 0.43) + 8 * pulse(0.43, 0.6, 0.68, 0.92);
      p.lid = blink(0.31);
      p.beak = pulse(0.46, 0.56, 0.7, 0.88);
      break;
    case "win":
      hop(0.235, 0.545);
      hop(0.815, 0.19);
      p.roll = -10 * pulse(0.14, 0.41, 0.52, 0.79) + 6 * spring(t - 0.79);
      p.wing += 12 * pulse(0.245, 0.51, 0.57, 0.85);
      p.beak = pulse(0.19, 0.32, 0.62, 0.82);
      p.lid = blink(0.086) + blink(0.733);
      break;
    case "streak":
      hop(0.12, 0.245);
      hop(0.42, 0.305);
      hop(0.77, 0.425);
      p.wing += 13 * pulse(0.77, 0.94, 1.04, 1.24);
      p.turn = Math.sin((t - 0.1) * 14) * pulse(0, 0.2, 0.95, 1.31);
      p.beak = pulse(0.76, 0.86, 1.01, 1.2);
      p.lid = blink(1.12);
      break;
    case "sleep": {
      const tuck = pulse(0.06, 0.65, 1.01, 1.51);
      p.breath = -6 * tuck + 1.3 * spring(t - 1.41);
      p.tilt = 17 * tuck + 3 * spring(t - 0.6);
      p.lid = pulse(0.1, 0.43, 1.22, 1.395);
      p.gaze = 0.55 * tuck;
      p.beak = -0.5 * tuck;
      p.turn = -0.8 * tuck;
      break;
    }
    case "wave":
      p.wing = pulse(0, 0.24, 0.67, 1.02) * (23 + 10 * Math.sin(t * 21 - 2));
      p.tilt = -8 * pulse(0, 0.21, 0.66, 1.07);
      p.roll = 6 * pulse(0.045, 0.34, 0.7, 1.04);
      p.beak = pulse(0.08, 0.22, 0.42, 0.59);
      p.lid = blink(0.74);
      break;
    case "arrive":
      hop(0.12, 0.405);
      p.x = -9 * pulse(0, 0.1, 0.14, 0.54);
      p.roll = 7 * pulse(0, 0.21, 0.31, 0.57);
      p.lid = blink(0.45);
      break;
    case "hop":
      hop(0.12, 0.24);
      break;
  }
  // Damp the small residual deflections to exactly zero before the cycle repeats.
  const fade = ease((end - t) / 0.14);
  for (const k of Object.keys(p) as (keyof MarkPose)[]) p[k] *= fade;
  return p;
}
