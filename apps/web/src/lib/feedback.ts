import { type HapticEvent, haptic } from "./haptics";
import { type SoundName, sound } from "./sound";

const touch: Partial<Record<SoundName, HapticEvent>> = {
  land: "land",
  connect: "connect",
  cut: "cut",
  right: "connect",
  wrong: "failure",
  finish: "pass",
  perfect: "pass",
  pass: "pass",
  level: "pass",
  chest: "pass",
  streak: "land",
};
/** Sound and vibration for one act of the learner. Call it in the handler of that act. */
export function feedback(name: SoundName, options: { combo?: number } = {}) {
  sound(name, options);
  const pattern = touch[name];
  if (pattern) haptic(pattern, "player");
}
