import { useCallback, useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { feedback } from "../../lib/feedback";
import type { Translate } from "../../lib/i18n";
import type { Voice } from "./voice";

interface Take {
  url: string;
  extension: string;
}
const release = (stream: MediaStream) => {
  for (const track of stream.getTracks()) track.stop();
};

/** Only the download link can move a take out of the open page. */
export function useRecorder(voice: Voice) {
  const [status, setMicState] = useState<"idle" | "waiting" | "recording" | "denied" | "mic">(
    "idle",
  );
  const [takes, setTakes] = useState<Record<string, Take>>({});
  const urls = useRef(new Set<string>());
  const current = useRef<MediaRecorder | null>(null);
  const request = useRef(0);
  const monitor = useRef<HTMLAudioElement | null>(null);
  const stop = useCallback(() => {
    const recorder = current.current;
    request.current++;
    current.current = null;
    if (recorder) {
      if (recorder.state !== "inactive") recorder.stop();
      release(recorder.stream);
      feedback("stop");
    }
    setMicState("idle");
  }, []);
  const generation = useRef(0);
  const reset = useCallback(() => {
    generation.current++;
    stop();
    monitor.current?.pause();
    for (const url of urls.current) URL.revokeObjectURL(url);
    urls.current.clear();
    setTakes({});
  }, [stop]);
  useEffect(() => {
    const hidden = () => {
      if (document.hidden) stop();
    };
    document.addEventListener("visibilitychange", hidden);
    window.addEventListener("pagehide", reset);
    return () => {
      reset();
      document.removeEventListener("visibilitychange", hidden);
      window.removeEventListener("pagehide", reset);
    };
  }, [reset, stop]);
  useEffect(() => {
    if (voice.playing) monitor.current?.pause();
  }, [voice.playing]);
  const start = async (id: string) => {
    voice.stop();
    monitor.current?.pause();
    if (!navigator.mediaDevices?.getUserMedia || typeof MediaRecorder === "undefined") {
      setMicState("mic");
      return;
    }
    const token = ++request.current;
    const round = generation.current;
    feedback("record");
    setMicState("waiting");
    let stream: MediaStream | undefined;
    try {
      stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      if (token !== request.current || document.hidden) {
        release(stream);
        return;
      }
      const recorder = new MediaRecorder(stream);
      const chunks: Blob[] = [];
      recorder.ondataavailable = (event) => {
        if (event.data.size) chunks.push(event.data);
      };
      recorder.onerror = () => {
        if (recorder === current.current) {
          stop();
          setMicState("mic");
        }
      };
      recorder.onstop = () => {
        release(recorder.stream);
        if (round !== generation.current) return;
        if (recorder === current.current) stop();
        if (!chunks.length) {
          setMicState("mic");
          return;
        }
        const type = chunks[0]?.type || recorder.mimeType;
        const url = URL.createObjectURL(new Blob(chunks, { type }));
        urls.current.add(url);
        const extension = type.includes("mp4") ? "m4a" : type.includes("ogg") ? "ogg" : "webm";
        setTakes((previous) => ({ ...previous, [id]: { url, extension } }));
      };
      recorder.start(1000);
      current.current = recorder;
      setMicState("recording");
    } catch (error) {
      if (stream) release(stream);
      if (token === request.current)
        setMicState(
          error instanceof DOMException && error.name === "NotAllowedError" ? "denied" : "mic",
        );
    }
  };
  const remove = (id: string) => {
    const take = takes[id];
    if (!take) return;
    URL.revokeObjectURL(take.url);
    urls.current.delete(take.url);
    setTakes(({ [id]: removed, ...rest }) => rest);
  };
  return {
    status,
    takes,
    start,
    stop,
    reset,
    remove,
    monitor,
    busy: status === "recording" || status === "waiting",
  };
}
export type Recorder = ReturnType<typeof useRecorder>;

function Playback({
  url,
  recorder,
  voice,
  t,
}: {
  url: string;
  recorder: Recorder;
  voice: Voice;
  t: Translate;
}) {
  const [playing, setPlaying] = useState(false);
  const [failed, setFailed] = useState(false);
  const player = useRef<HTMLAudioElement | null>(null);
  useEffect(() => {
    const audio = new Audio(url);
    player.current = audio;
    audio.onpause = () => setPlaying(false);
    audio.onended = () => setPlaying(false);
    audio.onplaying = () => setPlaying(true);
    return () => {
      audio.pause();
      audio.removeAttribute("src");
      if (recorder.monitor.current === audio) recorder.monitor.current = null;
    };
  }, [url, recorder.monitor]);
  return (
    <>
      <button
        type="button"
        className="btn btn-secondary"
        onClick={() => {
          const audio = player.current;
          if (!audio) return;
          if (playing) {
            audio.pause();
            return;
          }
          voice.stop();
          recorder.monitor.current?.pause();
          recorder.monitor.current = audio;
          setFailed(false);
          void audio.play().catch(() => setFailed(true));
        }}
      >
        <Icon name={playing ? "pause" : "run"} />
        {t(playing ? "interview.round.pause" : "interview.room.yours")}
      </button>
      {failed && <p role="alert">{t("interview.room.playFailed")}</p>}
    </>
  );
}

export function Recording({
  recorder,
  id,
  voice,
  t,
  readOnly = false,
}: {
  recorder: Recorder;
  id: string;
  voice: Voice;
  t: Translate;
  readOnly?: boolean;
}) {
  const take = recorder.takes[id];
  const { status, busy } = recorder;
  if (readOnly && !take) return null;
  return (
    <div className="room-recorder">
      {take ? (
        <>
          <Playback url={take.url} recorder={recorder} t={t} voice={voice} />
          <a
            className="btn btn-text"
            href={take.url}
            download={`interview-${id}.${take.extension}`}
          >
            <Icon name="download" />
            {t("interview.room.keep")}
          </a>
          <button type="button" className="btn btn-text" onClick={() => recorder.remove(id)}>
            {t("interview.room.remove")}
          </button>
        </>
      ) : (
        <>
          <button
            type="button"
            className="btn btn-secondary"
            data-recording={busy}
            onClick={() => (busy ? recorder.stop() : void recorder.start(id))}
          >
            <svg
              aria-hidden="true"
              viewBox="0 0 24 24"
              width="21"
              height="21"
              fill="none"
              stroke="currentColor"
              strokeWidth="2"
              strokeLinecap="round"
            >
              {busy ? (
                <rect x="5" y="5" width="14" height="14" rx="3" fill="currentColor" />
              ) : (
                <>
                  <rect x="9" y="2" width="6" height="13" rx="3" />
                  <path d="M5 11a7 7 0 0 0 14 0M12 18v4" />
                </>
              )}
            </svg>
            {t(busy ? "interview.room.stopRecord" : "interview.room.record")}
          </button>
          {status === "waiting" && <span role="status">{t("interview.room.wait")}</span>}
          {(status === "mic" || status === "denied") && (
            <span role="alert">{t(`interview.room.${status}`)}</span>
          )}
        </>
      )}
      {!readOnly && <p className="case-muted">{t("interview.room.private")}</p>}
    </div>
  );
}
