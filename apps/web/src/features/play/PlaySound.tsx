import { useSyncExternalStore } from "react";
import { feedback } from "../../lib/feedback";
import { useMessages } from "../../lib/i18n";
import { setSoundOn, soundOn } from "../../lib/sound";
import "./sound.css";

const subscribe = (update: () => void) => {
  document.addEventListener("cogore:sound", update);
  window.addEventListener("storage", update);
  return () => {
    document.removeEventListener("cogore:sound", update);
    window.removeEventListener("storage", update);
  };
};

export function PlaySound() {
  const { t } = useMessages();
  const on = useSyncExternalStore(subscribe, soundOn, () => true);
  return (
    <button
      type="button"
      className="play-sound"
      aria-pressed={on}
      aria-label={t("game.sound")}
      title={t("game.sound")}
      onClick={() => {
        setSoundOn(!soundOn());
        if (soundOn()) feedback("pick");
      }}
    >
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path fill="currentColor" d="M4.5 9.5h3l4.5-4v13l-4.5-4h-3z" />
        <path
          d={
            on
              ? "M15.5 9.2a4 4 0 0 1 0 5.6M18.2 6.8a7.6 7.6 0 0 1 0 10.4"
              : "M16 9.6l4.8 4.8M20.8 9.6L16 14.4"
          }
        />
      </svg>
    </button>
  );
}
