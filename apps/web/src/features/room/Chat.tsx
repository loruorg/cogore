import type { Locale } from "@cogore/i18n";
import { useEffect, useId, useRef, useState } from "react";
import { api, mutation } from "../../lib/api";
import type { Translate } from "../../lib/i18n";
import { ReportButton } from "../moderation/ReportButton";
import { TraceAvatar } from "../ranks/avatar";
import { CHAT_MAX, type ChatMessage, type RoomMember } from "./data";

/**
 * Room chat: the server checks every message before others see it. A held
 * message stays visible to its author only, with a plain note. Others' messages carry
 * a report action.
 */
export function Chat({
  roomId,
  me,
  members,
  messages,
  closed,
  canSend,
  add,
  t,
  locale,
}: {
  roomId: string;
  me: string;
  members: ReadonlyMap<string, RoomMember>;
  messages: readonly ChatMessage[];
  closed: boolean;
  canSend: boolean;
  add: (message: ChatMessage) => void;
  t: Translate;
  locale: Locale;
}) {
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const list = useRef<HTMLOListElement>(null);
  const inputId = useId();
  const time = new Intl.DateTimeFormat(locale, { hour: "numeric", minute: "2-digit" });
  const count = messages.length;
  useEffect(() => {
    // New messages scroll into view; the list keeps its own scroll (never the page).
    void count;
    const node = list.current;
    if (node) node.scrollTop = node.scrollHeight;
  }, [count]);
  const send = async (event: { preventDefault(): void }) => {
    event.preventDefault();
    const value = text.trim();
    if (!value || busy || closed || !canSend) return;
    if (Array.from(value).length > CHAT_MAX) {
      setError(t("room.chat.tooLong"));
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const response = await api.POST("/v1/rooms/{id}/chat", {
        ...mutation,
        params: { ...mutation.params, path: { id: roomId } },
        body: { text: value },
        signal: AbortSignal.timeout(20_000),
      });
      if (response.data) {
        add(response.data);
        setText("");
      } else
        setError(
          t(
            response.response.status === 429
              ? "room.chat.slow"
              : response.response.status === 403
                ? "room.chat.muted"
                : "room.chat.failed",
          ),
        );
    } catch {
      setError(t(navigator.onLine ? "room.chat.failed" : "room.offline"));
    } finally {
      setBusy(false);
    }
  };
  return (
    <section className="room-chat" aria-label={t("room.chat.title")}>
      {messages.length === 0 ? (
        <p className="room-quiet">{t("room.chat.empty")}</p>
      ) : (
        <ol ref={list} className="room-chat-list" aria-live="polite" aria-relevant="additions">
          {messages.map((message) => {
            const author = members.get(message.userId);
            const mine = message.userId === me;
            const when = new Date(message.createdAt);
            return (
              <li
                key={message.id}
                className={mine ? "room-message room-message-mine" : "room-message"}
              >
                <p className="room-message-head">
                  <TraceAvatar id={message.userId} />
                  <span className="room-message-author">
                    {mine ? t("room.you") : (author?.handle ?? t("room.chat.formerMember"))}
                  </span>
                  <span className="room-quiet tabular">
                    {Number.isNaN(when.getTime()) ? "" : time.format(when)}
                  </span>
                </p>
                <p className="room-message-text">{message.text}</p>
                {message.status === "hidden" && <p className="room-quiet">{t("room.chat.held")}</p>}
                {!mine && message.status === "ok" && (
                  <ReportButton target={{ subjectKind: "chat_message", subjectId: message.id }} />
                )}
              </li>
            );
          })}
        </ol>
      )}
      {closed ? (
        <p className="room-quiet">{t("room.closed")}</p>
      ) : canSend ? (
        <form className="room-chat-form" onSubmit={(event) => void send(event)}>
          <label className="sr-only" htmlFor={inputId}>
            {t("room.chat.label")}
          </label>
          <textarea
            id={inputId}
            rows={2}
            maxLength={CHAT_MAX}
            enterKeyHint="send"
            value={text}
            disabled={busy}
            placeholder={t("room.chat.placeholder")}
            onChange={(event) => setText(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
                event.preventDefault();
                event.currentTarget.form?.requestSubmit();
              }
            }}
          />
          <button type="submit" className="btn btn-text" disabled={busy || !text.trim()}>
            {t(busy ? "room.chat.sending" : "room.chat.send")}
          </button>
        </form>
      ) : (
        <p className="room-quiet">{t("room.chat.viewer")}</p>
      )}
      {error && (
        <p className="room-quiet" role="alert">
          {error}
        </p>
      )}
      <p className="room-quiet room-chat-note">{t("room.chat.note")}</p>
    </section>
  );
}
