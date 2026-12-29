import {
  goToPhase,
  pauseClock,
  pressure,
  resumeClock,
  spentAt,
  think,
  timeUsed,
} from "@cogore/study/interview";
import { useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import type { Translate } from "../../lib/i18n";
import type { CaseData } from "./data";
import { currentLine, type Draft } from "./draft";
import { Html, InlineHtml } from "./Html";
import { Line } from "./Line";
import { type Recorder, Recording } from "./Recorder";
import { ScratchPad } from "./ScratchPad";
import { Clock, clockText, Replay, Stage } from "./Stage";
import type { Voice } from "./voice";

interface Props {
  data: CaseData;
  draft: Draft;
  recorder: Recorder;
  voice: Voice;
  onDraft: (part: Partial<Draft>) => void;
  onScore: () => void;
  onDiscard: () => void;
  t: Translate;
}

export function Live({ data, draft, recorder, voice, onDraft, onScore, onDiscard, t }: Props) {
  const [now, setNow] = useState(() => Date.now());
  const [sure, setSure] = useState(false);
  const top = useRef<HTMLDivElement>(null);
  const caption = useRef<HTMLDivElement>(null);
  const { clock, timeline, asked, turns } = draft;
  const { phase, since } = clock;
  const step = data.plan[phase];
  const paused = since === null;
  const thinking = since !== null && since > now;
  const spent = spentAt(clock, now);
  const total = (step?.minutes ?? 0) * 60_000;
  const left = total - (spent[phase] ?? 0);
  const line = currentLine(timeline, thinking);
  const last = phase === data.plan.length - 1;
  const changing = line.startsWith("turn") || line.startsWith("answer");
  const turnIndex = Number(line.match(/\d+$/u)?.[0]);
  const take = changing ? `turn${turnIndex}` : `phase${phase}`;
  const prompt = pressure(
    phase,
    data.plan.length,
    1 - left / total,
    asked.length,
    timeline.some((item) => item.line === "check"),
    turns,
    data.turns.length,
  );
  const auto = useRef(false);
  useEffect(() => {
    top.current?.focus({ preventScroll: true });
    scrollTo({ top: 0 });
  }, []);
  useEffect(() => {
    setNow(Date.now());
    if (paused) return;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [paused]);

  const say = (next: string, part: Partial<Draft> = {}, automatic = false) => {
    const at = Date.now();
    setNow(at);
    recorder.stop();
    onDraft({
      ...part,
      timeline: [...timeline, { id: timeline.length, line: next, at: timeUsed(clock, at) }],
    });
    voice.play(data.clips[next]);
    if (!automatic) {
      caption.current?.focus({ preventScroll: true });
      scrollTo({ top: 0, behavior: "instant" });
    }
  };
  const nextTurn = (automatic = false) => say(`turn${turns}`, { turns: turns + 1 }, automatic);
  useEffect(() => {
    if (!prompt) {
      auto.current = false;
      return;
    }
    if (
      auto.current ||
      paused ||
      thinking ||
      voice.playing ||
      recorder.busy ||
      document.hidden ||
      document.activeElement?.closest(".case-pad")
    )
      return;
    const lastAt = timeline.at(-1)?.at ?? 0;
    if (timeUsed(clock, now) - lastAt < 15_000) return;
    auto.current = true;
    if (prompt === "check") say("check", {}, true);
    else nextTurn(true);
  });
  if (!step) return null;
  const jump = (index: number) =>
    say(`phase${index}`, { clock: goToPhase(clock, index, Date.now()) });
  const toggle = () => {
    const at = Date.now();
    voice.stop();
    recorder.stop();
    onDraft({
      clock: thinking
        ? { ...clock, since: at }
        : paused
          ? resumeClock(clock, at)
          : pauseClock(clock, at),
    });
    setNow(at);
  };
  return (
    <div className="case-round" ref={top} tabIndex={-1}>
      <div className="case-bar">
        <div className="case-bar-row">
          <div className="case-phase" aria-live="polite">
            <h1>{step.phase}</h1>
            <span className="tabular">
              {t("interview.round.phase", { number: phase + 1, total: data.plan.length })}
            </span>
          </div>
          <Clock total={thinking ? 60000 : total} left={thinking ? since - now : left}>
            {paused
              ? t("interview.round.paused")
              : t(left >= 0 || thinking ? "interview.round.left" : "interview.round.over", {
                  time: clockText(thinking ? since - now : left),
                })}
          </Clock>
          <div className="case-bar-actions">
            <button type="button" className="btn btn-text" onClick={toggle}>
              {t(
                thinking
                  ? "interview.room.ready"
                  : paused
                    ? "interview.round.continue"
                    : "interview.round.pause",
              )}
            </button>
            {!thinking && !paused && (
              <button
                type="button"
                className="btn btn-text"
                onClick={() => say("think", { clock: think(clock, Date.now()) })}
              >
                {t("interview.room.think")}
              </button>
            )}
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => (last ? onScore() : jump(phase + 1))}
            >
              {t(last ? "interview.round.score" : "interview.round.next")}
            </button>
          </div>
        </div>
        <ol className="case-strip" aria-label={t("interview.round.phases")}>
          {data.plan.map((item, index) => (
            <li
              key={item.phase}
              style={{ flexGrow: item.minutes }}
              aria-current={index === phase ? "step" : undefined}
            >
              <button
                type="button"
                title={item.phase}
                aria-label={item.phase}
                onClick={() => jump(index)}
              >
                <span>
                  <span
                    style={{
                      transform: `scaleX(${index === phase ? Math.max(0, left / total) : spent[index] ? 1 : 0})`,
                    }}
                  />
                </span>
              </button>
            </li>
          ))}
        </ol>
      </div>
      <div className="case-columns">
        <div className="case-room">
          <div className="room-main" ref={caption} tabIndex={-1}>
            <Stage
              kind={data.kind}
              voice={voice}
              hash={data.clips[line]}
              disabled={recorder.busy}
              t={t}
              action={
                recorder.busy
                  ? "listen"
                  : line.startsWith("ask")
                    ? "ask"
                    : line === "check" || changing
                      ? "turn"
                      : "rest"
              }
            >
              {line === "check" && <strong>{t("interview.room.red")}</strong>}
              {changing && <strong>{t("interview.room.follow")}</strong>}
              <Line data={data} line={line} t={t} />
            </Stage>
            {thinking && <p className="case-muted">{t("interview.room.minute")}</p>}
            {!thinking && <Recording id={take} recorder={recorder} voice={voice} t={t} />}
            {line.startsWith("turn") && (
              <button
                className="btn btn-secondary"
                type="button"
                onClick={() =>
                  say(`answer${turnIndex}`, {
                    compared: [...new Set([...draft.compared, turnIndex])],
                  })
                }
              >
                {t("interview.round.changeShow")}
              </button>
            )}
          </div>
          {line !== "open" && (
            <details className="room-details">
              <summary>{t("interview.case.prompt")}</summary>
              <Html className="case-prompt" html={data.prompt} />
              <Replay t={t} voice={voice} hash={data.clips.open} disabled={recorder.busy} />
            </details>
          )}
          {asked.length < data.clarify.length && (
            <section aria-labelledby="case-ask">
              <h2 id="case-ask">{t("interview.round.ask")}</h2>
              <p className="case-muted">{t("interview.round.askLead")}</p>
              <ul className="case-questions">
                {data.clarify.map(
                  (item, index) =>
                    !asked.includes(index) && (
                      <li key={item.ask}>
                        <button
                          type="button"
                          onClick={() => say(`ask${index}`, { asked: [...asked, index] })}
                        >
                          <InlineHtml html={item.ask} />
                          <Icon name="forward" />
                        </button>
                      </li>
                    ),
                )}
              </ul>
            </section>
          )}
          {(phase > 0 || turns > 0) && (
            <section aria-labelledby="case-changes">
              <h2 id="case-changes">{t("interview.round.change")}</h2>
              <p className="case-muted">{t("interview.round.changeLead")}</p>
              {data.turns.slice(0, turns).map((turn, index) => (
                <details key={turn.ask} className="room-details">
                  <summary>
                    <InlineHtml html={turn.ask} />
                  </summary>
                  <Replay
                    voice={voice}
                    hash={data.clips[`turn${index}`]}
                    disabled={recorder.busy}
                    t={t}
                  />
                  {draft.compared.includes(index) ? (
                    <>
                      <Html html={turn.answer} />
                      <Replay
                        voice={voice}
                        hash={data.clips[`answer${index}`]}
                        disabled={recorder.busy}
                        t={t}
                        example
                      />
                    </>
                  ) : (
                    <button
                      type="button"
                      className="btn btn-text"
                      onClick={() =>
                        say(`answer${index}`, { compared: [...draft.compared, index] })
                      }
                    >
                      {t("interview.round.changeShow")}
                    </button>
                  )}
                </details>
              ))}
              {turns < data.turns.length ? (
                <button className="btn btn-secondary" type="button" onClick={() => nextTurn()}>
                  {t("interview.round.changeNext")}
                </button>
              ) : (
                <p>{t("interview.round.changeNone")}</p>
              )}
            </section>
          )}
        </div>
        <div className="case-board">
          <section aria-labelledby="case-whiteboard">
            <h2 id="case-whiteboard">{t("interview.room.facts")}</h2>
            {!asked.length && <p className="case-muted">{t("interview.room.blank")}</p>}
            {[...asked].reverse().map((index) => (
              <details open key={index} className="room-fact">
                <summary>
                  <InlineHtml html={data.clarify[index]?.ask ?? ""} />
                </summary>
                <Html html={data.clarify[index]?.answer ?? ""} />
                <Replay
                  voice={voice}
                  t={t}
                  hash={data.clips[`ask${index}`]}
                  disabled={recorder.busy}
                />
              </details>
            ))}
          </section>
          <ScratchPad
            notes={draft.notes}
            estimates={draft.estimates}
            onNotes={(notes) => onDraft({ notes })}
            onEstimates={(estimates) => onDraft({ estimates })}
            t={t}
          />
        </div>
      </div>
      <p className="case-discard">
        <button
          className="btn btn-text"
          type="button"
          onBlur={() => setSure(false)}
          onClick={() => (sure ? onDiscard() : setSure(true))}
        >
          {t(sure ? "interview.round.discardSure" : "interview.round.discard")}
        </button>
      </p>
    </div>
  );
}
