import { type HapticEvent, haptic } from "./haptics";
import { type PlayOptions, type SoundName, sound } from "./sound";

const touch: Partial<Record<SoundName, HapticEvent>> = {
  land: "land",
  connect: "connect",
  cut: "cut",
  right: "connect",
  near: "land",
  wrong: "failure",
  done: "land",
  finish: "pass",
  perfect: "pass",
  pass: "pass",
  level: "pass",
  chest: "pass",
  streak: "land",
  match: "pass",
  go: "land",
  win: "pass",
  lose: "failure",
};
/** Sound and vibration for one act of the learner. Call it in the handler of that act. */
export function feedback(name: SoundName, options: PlayOptions = {}) {
  sound(name, options);
  const pattern = touch[name];
  if (pattern) haptic(pattern, "player");
}
