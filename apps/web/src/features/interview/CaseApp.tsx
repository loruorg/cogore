import { pauseClock, resumeClock, roundScore, startClock, timeUsed } from "@cogore/study/interview";
import { useEffect, useRef, useState } from "react";
import { feedback } from "../../lib/feedback";
import { useMessages } from "../../lib/i18n";
import { quietOn } from "../../lib/quiet";
import type { CaseData } from "./data";
import { currentLine, type Draft, readDraft, saveDraft } from "./draft";
import { Live } from "./Live";
import { useRecorder } from "./Recorder";
import { saveRound } from "./results";
import { Score } from "./Score";
import { Scorecard } from "./Scorecard";
import { VoiceSwitch } from "./Stage";
import { dayScores, storeDay } from "./schedule";
import { useClips, useVoice } from "./voice";

const fresh = (phases: number): Draft => ({
  clock: startClock(phases, Date.now()),
  timeline: [{ id: 0, line: "open", at: 0 }],
  asked: [],
  turns: 0,
  compared: [],
  notes: "",
  estimates: [{ id: 1, label: "", sum: "" }],
  marks: {},
  scoring: false,
});

export default function CaseApp({ data }: { data: CaseData }) {
  const { t } = useMessages();
  const phases = data.plan.length;
  const [ready, setReady] = useState(false);
  const [saved, setSaved] = useState<Draft | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [card, setCard] = useState<{ draft: Draft; failed: boolean } | null>(null);
  const [day, setDay] = useState<number[] | null>(null);
  const [dayFailed, setDayFailed] = useState(false);
  const voice = useVoice();
  const offline = useClips([data.clips], voice.on);
  const recorder = useRecorder(voice);
  const open = useRef(draft);
  open.current = draft;

  useEffect(() => {
    setSaved(readDraft(data.id, phases));
    setReady(true);
    const scores = dayScores();
    if (
      new URLSearchParams(location.search).get("day") === "1" &&
      data.day[scores.length]?.id === data.id
    )
      setDay(scores);
  }, [data.id, data.day, phases]);
  useEffect(() => {
    if (draft) saveDraft(data.id, draft);
  }, [draft, data.id]);
  useEffect(() => {
    const keep = () => {
      const now = open.current;
      if (now && document.visibilityState === "hidden")
        saveDraft(data.id, { ...now, clock: pauseClock(now.clock, Date.now()) });
    };
    document.addEventListener("visibilitychange", keep);
    addEventListener("pagehide", keep);
    return () => {
      document.removeEventListener("visibilitychange", keep);
      removeEventListener("pagehide", keep);
    };
  }, [data.id]);

  const change = (part: Partial<Draft>) => setDraft((now) => (now ? { ...now, ...part } : now));
  const drop = () => {
    recorder.reset();
    voice.stop();
    saveDraft(data.id, null);
    setSaved(null);
    setDraft(null);
  };
  const start = () => {
    setCard(null);
    setDraft(fresh(phases));
    voice.play(data.clips.open);
  };
  const finish = (done: Draft) => {
    drop();
    if (!quietOn()) feedback("finish");
    const score = roundScore(data.rubric, done.marks);
    if (day && data.day[day.length]?.id === data.id) {
      const updated = [...day, score];
      setDayFailed(!storeDay(updated));
      setDay(updated);
    }
    setCard({ draft: done, failed: false });
    void saveRound({
      case: data.id,
      score,
      marks: done.marks,
      ms: timeUsed(done.clock, Date.now()),
    }).catch(() =>
      setCard((current) => (current?.draft === done ? { draft: done, failed: true } : current)),
    );
  };
  if (draft?.scoring)
    return (
      <Score
        data={data}
        given={draft.marks}
        recorder={recorder}
        voice={voice}
        onMark={(row, mark) => change({ marks: { ...draft.marks, [row]: mark } })}
        onDone={() => finish(draft)}
        onBack={() => {
          voice.stop();
          change({ scoring: false, clock: resumeClock(draft.clock, Date.now()) });
        }}
        t={t}
      />
    );
  if (draft)
    return (
      <Live
        data={data}
        draft={draft}
        recorder={recorder}
        voice={voice}
        onDraft={change}
        onScore={() => {
          recorder.stop();
          voice.play(data.clips.close);
          change({ scoring: true, clock: pauseClock(draft.clock, Date.now()) });
        }}
        onDiscard={drop}
        t={t}
      />
    );
  if (card)
    return (
      <Scorecard
        data={data}
        draft={card.draft}
        failed={card.failed}
        day={day}
        dayFailed={dayFailed}
        voice={voice}
        onAgain={() => {
          setDay(null);
          start();
        }}
        t={t}
      />
    );
  return (
    <div className="case-start">
      {day && (
        <p>{t("interview.room.dayPosition", { number: day.length + 1, total: data.day.length })}</p>
      )}
      <button
        className="btn btn-primary btn-lg"
        type="button"
        disabled={!ready}
        onClick={() => {
          if (!saved) {
            start();
            return;
          }
          setDraft(
            saved.scoring ? saved : { ...saved, clock: resumeClock(saved.clock, Date.now()) },
          );
          voice.play(data.clips[saved.scoring ? "close" : currentLine(saved.timeline, false)]);
        }}
      >
        {t(saved ? "interview.case.resume" : "interview.case.start")}
      </button>
      <VoiceSwitch voice={voice} t={t} />
      {offline && <span className="case-muted">{t("interview.room.saved")}</span>}
      <p className="case-muted">{t("interview.case.offer", { minutes: data.minutes })}</p>
    </div>
  );
}
