import { useEffect, useRef, useState } from "react";
import { feedback } from "../../lib/feedback";
import { quietOn } from "../../lib/quiet";
import type { Reward } from "../../state/game";
// The study store listens for the board's first saved pass and awards it once.
import "../../state/study";

export function usePlayReward() {
  const waiting = useRef(false);
  const [xp, setXP] = useState(0);
  useEffect(() => {
    const root = document.documentElement;
    root.setAttribute("data-game-own", "");
    const earned = (event: Event) => {
      if (!waiting.current) return;
      waiting.current = false;
      const reward = (event as CustomEvent<Reward>).detail;
      if (root.hasAttribute("data-quiet") || quietOn()) return;
      setXP(reward.xp);
      if (reward.level) feedback("level");
      else if (reward.streak) feedback("streak");
    };
    document.addEventListener("cogore:reward", earned);
    return () => {
      document.removeEventListener("cogore:reward", earned);
      root.removeAttribute("data-game-own");
    };
  }, []);
  return {
    xp,
    expectReward(firstPass: boolean) {
      setXP(0);
      waiting.current = firstPass;
    },
  };
}
