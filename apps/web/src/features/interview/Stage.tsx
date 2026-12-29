import { type ReactNode, useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import type { Translate } from "../../lib/i18n";
import { PlaySound } from "../play/PlaySound";
import type { CaseData } from "./data";
import type { Voice } from "./voice";

type Kind = CaseData["kind"] | "spoken";
export type Reaction = "ask" | "turn" | "listen" | "rest";
const heads = {
  design: "M22 43Q22 24 41 24H79Q98 24 98 43V74Q98 93 79 93H41Q22 93 22 74Z",
  debugging: "M60 18C111 18 116 93 63 93H57C4 93 9 18 60 18Z",
  estimation: "M27 40Q31 24 47 24H73Q89 24 93 40L102 73Q106 93 84 93H36Q14 93 18 73Z",
  research:
    "M51 15Q60 10 69 15L96 34Q104 40 102 54L97 76Q94 93 76 93H44Q26 93 23 76L18 54Q16 40 24 34Z",
  leadership: "M17 53C17 1 103 1 103 53V62Q103 87 78 87H63L44 99V87Q17 87 17 62Z",
  spoken: "M30 44A30 30 0 0 1 90 44V66A30 30 0 0 1 30 66Z",
};

/** A mic, a lens, a ruler, an orbit, a speech bubble and a drafting table. */
export function Figure({
  kind,
  action = "rest",
  talking = false,
}: {
  kind: Kind;
  action?: Reaction;
  talking?: boolean;
}) {
  const ref = useRef<SVGSVGElement>(null);
  const [visible, setVisible] = useState(false);
  useEffect(() => {
    if (!ref.current || !globalThis.IntersectionObserver) return;
    const observer = new IntersectionObserver(([entry]) =>
      setVisible(Boolean(entry?.isIntersecting)),
    );
    observer.observe(ref.current);
    return () => observer.disconnect();
  }, []);
  return (
    <svg
      ref={ref}
      className="room-figure"
      data-action={action}
      data-speaking={talking && visible}
      aria-hidden="true"
      viewBox="0 0 120 116"
      fill="currentColor"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M26 110Q29 97 60 97Q91 97 94 110Z" />
      <g className="room-head">
        {kind === "design" && <path d="M36 20H84M46 12H74" stroke="currentColor" strokeWidth="5" />}
        {kind === "spoken" && (
          <path
            d="M22 54V66A38 38 0 0 0 98 66V54M60 103V110"
            stroke="currentColor"
            fill="none"
            strokeWidth="6"
          />
        )}
        {kind === "research" && (
          <ellipse
            cx="60"
            cy="56"
            rx="60"
            ry="21"
            fill="none"
            stroke="currentColor"
            strokeWidth="3"
            transform="rotate(-34 60 56)"
          />
        )}
        {kind === "estimation" && (
          <path d="M44 19V14M55 19V8M66 19V14M77 19V8" stroke="currentColor" strokeWidth="4" />
        )}
        <path d={heads[kind]} />
        {kind === "debugging" && (
          <path d="M32 30L19 16M88 30L101 16" stroke="currentColor" strokeWidth="7" />
        )}
        {kind === "leadership" && (
          <path d="M86 11Q107 20 110 39" stroke="currentColor" fill="none" strokeWidth="5" />
        )}
        <g fill="var(--mask)" className="room-eyes">
          {kind === "debugging" ? (
            <>
              <circle cx="46" cy="53" r="16" />
              <circle cx="46" cy="53" r="9" fill="currentColor" />
              <circle cx="48" cy="51" r="4" />
            </>
          ) : (
            <rect x="42" y="45" width="8" height="16" rx="4" />
          )}
          <rect x="70" y="45" width="8" height="16" rx="4" />
          <path
            d={
              action === "ask"
                ? "M51 70Q60 81 69 70"
                : action === "turn"
                  ? "M53 74L67 70"
                  : "M55 73H65"
            }
            stroke="var(--mask)"
            strokeWidth="4"
            fill="none"
            className="room-lips"
          />
        </g>
        {kind === "research" && <circle cx="106" cy="19" r="6" />}
        {action === "ask" && (
          <path stroke="currentColor" strokeWidth="4" fill="none" d="M97 11L101 15L110 5" />
        )}
        {action === "turn" && (
          <path stroke="currentColor" strokeWidth="4" d="M14 29V18M14 37V37.2" />
        )}
      </g>
    </svg>
  );
}

export function VoiceSwitch({ voice, t }: { voice: Voice; t: Translate }) {
  return (
    <div className="room-switch">
      <PlaySound />
      <span>{t(voice.on ? "interview.room.talk" : "interview.room.mute")}</span>
    </div>
  );
}
export function Replay({
  voice,
  hash,
  t,
  example = false,
  disabled = false,
}: {
  voice: Voice;
  hash?: string;
  t: Translate;
  example?: boolean;
  disabled?: boolean;
}) {
  if (!hash || !voice.on) return null;
  const active = voice.playing === hash;
  return (
    <span className="room-player">
      {active && (
        <button
          type="button"
          className="btn btn-text room-stop"
          aria-label={t("interview.room.stop")}
          onClick={voice.stop}
        >
          <svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true">
            <rect x="2" y="2" width="14" height="14" rx="3" fill="currentColor" />
          </svg>
        </button>
      )}
      <button
        className="btn btn-text room-replay"
        type="button"
        disabled={disabled}
        onClick={() => voice.play(hash)}
      >
        <Icon name={example ? "run" : "reset"} />
        {t(example ? "interview.room.listen" : "interview.room.replay")}
      </button>
    </span>
  );
}
export function Stage({
  voice,
  hash,
  kind,
  action = "rest",
  children,
  t,
  disabled = false,
}: {
  voice: Voice;
  hash?: string;
  kind: Kind;
  action?: Reaction;
  children: ReactNode;
  t: Translate;
  disabled?: boolean;
}) {
  return (
    <div className="room-stage">
      <Figure key={hash} kind={kind} action={action} talking={Boolean(voice.playing)} />
      <div className="room-dialogue">
        <div className="room-controls">
          <VoiceSwitch voice={voice} t={t} />
          <Replay voice={voice} hash={hash} t={t} disabled={disabled} />
        </div>
        <div aria-live="polite" aria-atomic="true" className="room-caption">
          {children}
        </div>
        {voice.failed && (
          <p role="status" className="case-muted">
            {t("interview.room.failed")}
          </p>
        )}
      </div>
    </div>
  );
}

export function clockText(ms: number) {
  const seconds = Math.ceil(Math.abs(ms) / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}
export function Clock({
  left,
  total,
  children,
}: {
  left: number;
  total: number;
  children: ReactNode;
}) {
  return (
    <div className="case-time tabular" role="timer" aria-live="off">
      <svg
        aria-hidden="true"
        viewBox="0 0 40 40"
        width="36"
        height="36"
        fill="none"
        strokeWidth="5"
      >
        <circle cx="20" cy="20" r="16" stroke="var(--study-soft-hover)" />
        <circle
          cx="20"
          cy="20"
          r="16"
          pathLength="1"
          stroke="currentColor"
          strokeDasharray="1"
          strokeDashoffset={1 - Math.max(0, Math.min(left / total, 1))}
          transform="rotate(-90 20 20)"
        />
      </svg>
      {children}
    </div>
  );
}
