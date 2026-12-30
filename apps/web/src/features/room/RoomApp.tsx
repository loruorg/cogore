import type { RoomEvent } from "@cogore/api-client/sync";
import { BoardModel, roots } from "@cogore/board";
import type { Locale, MessageKey } from "@cogore/i18n";
import type { CorePack } from "@cogore/schema";
import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { Sheet } from "../../components/Sheet";
import { type ApiTypes, api, mutation } from "../../lib/api";
import { copyText } from "../../lib/clipboard";
import { feedback } from "../../lib/feedback";
import { type Translate, useMessages } from "../../lib/i18n";
import { metricValue } from "../../lib/metrics";
import { loadPlayer, usePlayer } from "../../state/player";
import { AccountControl } from "../auth/AccountControl";
import { BoardControls } from "../board/Board";
import { boardLabels } from "../board/labels";
import { catalogOf, loadCore } from "../duel/content";
import { ReportButton } from "../moderation/ReportButton";
import { TraceAvatar } from "../ranks/avatar";
import { Chat } from "./Chat";
import {
  type ChatMessage,
  inviteFrom,
  mergeChat,
  type Room,
  type RoomMember,
  roomIdFrom,
  TITLE_MAX,
} from "./data";
import { Cursors, useFollow, usePresence } from "./presence";
import { useSyncedBoard } from "./synced-board";
import "./room.css";

export interface LevelOption {
  id: string;
  title: string;
  world: string;
}
export interface WorldOption {
  id: string;
  name: string;
}
type RunState = ApiTypes["RoomRunState"];

function useWide() {
  const [wide, setWide] = useState(() => matchMedia("(min-width: 900px)").matches);
  useEffect(() => {
    const query = matchMedia("(min-width: 900px)");
    const update = () => setWide(query.matches);
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }, []);
  return wide;
}

function CreateRoom({
  levels,
  worlds,
  t,
}: {
  levels: readonly LevelOption[];
  worlds: readonly WorldOption[];
  t: Translate;
}) {
  const [title, setTitle] = useState("");
  const [level, setLevel] = useState("");
  const [size, setSize] = useState(4);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<MessageKey | null>(null);
  const base = useId();
  const submit = async (event: { preventDefault(): void }) => {
    event.preventDefault();
    const value = title.trim();
    if (!value || busy) return;
    setBusy(true);
    setError(null);
    try {
      const response = await api.POST("/v1/rooms", {
        ...mutation,
        body: { title: value, maxMembers: size, levelRef: level || null },
        signal: AbortSignal.timeout(20_000),
      });
      if (response.data) {
        location.assign(`/room/${encodeURIComponent(response.data.id)}`);
        return;
      }
      setError(response.response.status === 429 ? "room.create.limit" : "room.create.failed");
    } catch {
      setError(navigator.onLine ? "room.create.failed" : "room.offline");
    }
    setBusy(false);
  };
  return (
    <form className="room-create" onSubmit={(event) => void submit(event)}>
      <span className="room-mark" aria-hidden="true">
        <Icon name="board" />
      </span>
      <h2>{t("room.create.title")}</h2>
      <p className="room-quiet">{t("room.create.lead")}</p>
      <label className="room-field" htmlFor={`${base}-title`}>
        <span>{t("room.create.name")}</span>
        <input
          id={`${base}-title`}
          required
          maxLength={TITLE_MAX}
          value={title}
          autoComplete="off"
          enterKeyHint="done"
          onChange={(event) => setTitle(event.target.value)}
        />
      </label>
      <label className="room-field" htmlFor={`${base}-level`}>
        <span>{t("room.create.level")}</span>
        <span className="room-select">
          <select
            id={`${base}-level`}
            value={level}
            onChange={(event) => setLevel(event.target.value)}
          >
            <option value="">{t("room.create.empty")}</option>
            {worlds.map((world) => {
              const options = levels.filter((item) => item.world === world.id);
              return options.length ? (
                <optgroup key={world.id} label={world.name}>
                  {options.map((item) => (
                    <option key={item.id} value={item.id}>
                      {item.title}
                    </option>
                  ))}
                </optgroup>
              ) : null;
            })}
          </select>
        </span>
      </label>
      <label className="room-field room-field-short" htmlFor={`${base}-size`}>
        <span>{t("room.create.size")}</span>
        <span className="room-select">
          <select
            id={`${base}-size`}
            value={size}
            onChange={(event) => setSize(Number(event.target.value))}
          >
            {[2, 3, 4, 5, 6, 7, 8].map((count) => (
              <option key={count} value={count}>
                {count}
              </option>
            ))}
          </select>
        </span>
      </label>
      <div className="room-create-actions">
        <button type="submit" className="btn btn-primary" disabled={busy || !title.trim()}>
          {t(busy ? "room.create.starting" : "room.create.start")}
        </button>
      </div>
      {error && (
        <p className="room-quiet" role="alert">
          {t(error)}
        </p>
      )}
    </form>
  );
}

function InviteSheet({ roomId, close, t }: { roomId: string; close: () => void; t: Translate }) {
  const [role, setRole] = useState<"editor" | "viewer">("editor");
  const [link, setLink] = useState<string | null>(null);
  const [note, setNote] = useState<MessageKey | null>(null);
  const [busy, setBusy] = useState(false);
  const base = useId();
  const make = async () => {
    setBusy(true);
    setNote(null);
    try {
      const response = await api.POST("/v1/rooms/{id}/invite", {
        ...mutation,
        params: { ...mutation.params, path: { id: roomId } },
        body: { role },
        signal: AbortSignal.timeout(15_000),
      });
      if (response.data) setLink(response.data.url);
      else setNote(response.response.status === 429 ? "room.invite.limit" : "room.invite.failed");
    } catch {
      setNote("room.invite.failed");
    }
    setBusy(false);
  };
  return (
    <Sheet title={t("room.invite.title")} onClose={close} className="room-sheet">
      <div className="room-invite">
        <fieldset className="room-roles">
          <legend>{t("room.invite.role")}</legend>
          {(["editor", "viewer"] as const).map((value) => (
            <label key={value} className="room-radio">
              <input
                type="radio"
                name={`${base}-role`}
                value={value}
                checked={role === value}
                onChange={() => {
                  setRole(value);
                  setLink(null);
                }}
              />
              <span>{t(value === "editor" ? "room.invite.editor" : "room.invite.viewer")}</span>
            </label>
          ))}
        </fieldset>
        {link ? (
          <>
            <label className="room-field" htmlFor={`${base}-link`}>
              <span>{t("room.invite.link")}</span>
              <input
                id={`${base}-link`}
                readOnly
                value={link}
                onFocus={(event) => event.currentTarget.select()}
              />
            </label>
            <button
              type="button"
              className="btn btn-primary"
              onClick={() =>
                void copyText(link)
                  .then(() => setNote("room.invite.copied"))
                  .catch(() => setNote("room.invite.copyFailed"))
              }
            >
              {t("room.invite.copy")}
            </button>
          </>
        ) : (
          <button
            type="button"
            className="btn btn-primary"
            disabled={busy}
            onClick={() => void make()}
          >
            {t(busy ? "room.invite.making" : "room.invite.make")}
          </button>
        )}
        <p className="room-quiet">{t("room.invite.note")}</p>
        {note && (
          <p className="room-quiet" role="status">
            {t(note)}
          </p>
        )}
      </div>
    </Sheet>
  );
}

function runLine(run: RunState | null, t: Translate) {
  if (!run) return t("room.run.none");
  if (run.status === "running") return t("room.run.running");
  if (run.status === "paused") return t("room.run.paused");
  const report = run.report;
  if (!report) return t("room.run.complete");
  return t(report.pass ? "room.run.passed" : "room.run.failed", {
    p99: metricValue("p99", report.p99Ms),
    cost: metricValue("cost", report.costUsdMonth),
  });
}

/** The state of the last shared run, for its glyph. */
function runTone(run: RunState | null): "none" | "running" | "paused" | "pass" | "fail" | "done" {
  if (!run) return "none";
  if (run.status === "running") return "running";
  if (run.status === "paused") return "paused";
  if (!run.report) return "done";
  return run.report.pass ? "pass" : "fail";
}

function RunGlyph({ tone }: { tone: ReturnType<typeof runTone> }) {
  if (tone === "pass") return <Icon name="pass" />;
  if (tone === "fail") return <Icon name="fail" />;
  if (tone === "paused") return <Icon name="pause" />;
  if (tone === "running") return <span className="room-live-dot" aria-hidden="true" />;
  return <Icon name="minus" />;
}

function RoomView({ id, me, t, locale }: { id: string; me: string; t: Translate; locale: Locale }) {
  const [room, setRoom] = useState<Room | null>(null);
  const [problem, setProblem] = useState<MessageKey | null>(null);
  const [pack, setPack] = useState<CorePack | null>(null);
  const [chat, setChat] = useState<ChatMessage[]>([]);
  const [driver, setDriver] = useState<string | null>(null);
  const [run, setRun] = useState<RunState | null>(null);
  const [closed, setClosed] = useState(false);
  const [left, setLeft] = useState(false);
  const [following, setFollowing] = useState<string | null>(null);
  const [sheet, setSheet] = useState<"chat" | "invite" | null>(null);
  const [confirm, setConfirm] = useState(false);
  const [notice, setNotice] = useState<MessageKey | null>(null);
  const wrapper = useRef<HTMLDivElement>(null);
  const wide = useWide();
  const labels = useMemo(() => boardLabels(t, locale), [t, locale]);
  useEffect(() => {
    const abort = new AbortController();
    void (async () => {
      const code = inviteFrom(location.hash);
      if (code) {
        // The code is a secret: take it out of the address bar and history first.
        history.replaceState(history.state, "", `${location.pathname}${location.search}`);
        const joined = await api.POST("/v1/rooms/{id}/join", {
          ...mutation,
          params: { ...mutation.params, path: { id } },
          body: { inviteCode: code },
          signal: abort.signal,
        });
        if (joined.data) {
          setRoom(joined.data);
          return;
        }
        const status = joined.response.status;
        if (status === 429) setNotice("room.join.full");
        else if (status === 400) setNotice("room.join.invalid");
      }
      const response = await api.GET("/v1/rooms/{id}", {
        params: { path: { id } },
        signal: abort.signal,
      });
      if (abort.signal.aborted) return;
      if (response.data) setRoom(response.data);
      else setProblem(response.response.status === 404 ? "room.missing" : "room.failed");
    })().catch(() => {
      if (!abort.signal.aborted) setProblem(navigator.onLine ? "room.failed" : "room.offline");
    });
    return () => abort.abort();
  }, [id]);
  useEffect(() => {
    if (!room) return;
    setDriver(room.driverId ?? null);
    setClosed(Boolean(room.closedAt));
    void loadCore()
      .then(setPack)
      .catch(() => setProblem("room.contentFailed"));
    const abort = new AbortController();
    api
      .GET("/v1/rooms/{id}/chat", { params: { path: { id: room.id } }, signal: abort.signal })
      .then((response) => {
        if (response.data) setChat((old) => mergeChat(old, response.data.items));
      })
      .catch(() => {});
    return () => abort.abort();
  }, [room]);
  const onRoomEvent = useCallback(
    (event: RoomEvent) => {
      switch (event.type) {
        case "state":
          setDriver(event.data.driverId ?? null);
          setRun(event.data.run ?? null);
          break;
        case "driver_changed":
          setDriver(event.data.user_id ?? null);
          break;
        case "chat":
          if (event.data.userId !== me) feedback("message");
          setChat((old) => mergeChat(old, [event.data]));
          break;
        case "member_joined":
        case "member_role_changed":
          if (event.type === "member_joined" && event.data.userId !== me) feedback("join");
          setRoom((old) =>
            old
              ? {
                  ...old,
                  members: [
                    ...old.members.filter((member) => member.userId !== event.data.userId),
                    event.data,
                  ],
                }
              : old,
          );
          break;
        case "member_left":
          if (event.data.user_id !== me) feedback("leave");
          if (event.data.user_id === me) setLeft(true);
          setRoom((old) =>
            old
              ? {
                  ...old,
                  members: old.members.filter((member) => member.userId !== event.data.user_id),
                }
              : old,
          );
          break;
        case "closed":
          setClosed(true);
          break;
      }
    },
    [me],
  );
  const { state, model, provider, failed } = useSyncedBoard({
    docId: room && pack && !left ? room.boardId : null,
    token: async () => {
      const response = await api.POST("/v1/rooms/{id}/token", {
        ...mutation,
        params: { ...mutation.params, path: { id } },
        signal: AbortSignal.timeout(15_000),
      });
      if (!response.data) throw new Error(String(response.response.status));
      return response.data;
    },
    makeModel: (doc) => {
      if (!pack) return null;
      const levelId = roots(doc).meta.get("levelId");
      const level = typeof levelId === "string" ? pack.levels[levelId]?.spec : undefined;
      return new BoardModel(doc, catalogOf(pack), level, feedback);
    },
    onRoomEvent,
  });
  /** The level link lock of a room on a level, for the trace settings. */
  const roomLinkLock = (current: BoardModel) => {
    const levelId = roots(current.doc).meta.get("levelId");
    const level = typeof levelId === "string" && pack ? pack.levels[levelId]?.spec : undefined;
    return level?.limits.linkLock ? { lock: level.limits.linkLock, given: level.given } : null;
  };
  const members = room?.members ?? [];
  const memberIds = useMemo(() => new Set(members.map((member) => member.userId)), [members]);
  const handles = useMemo(
    () => new Map(members.map((member) => [member.userId, member.handle])),
    [members],
  );
  const memberMap = useMemo(
    () => new Map<string, RoomMember>(members.map((member) => [member.userId, member])),
    [members],
  );
  const peers = usePresence({ provider, model, wrapper, me, members: memberIds });
  const stopFollow = useCallback(() => setFollowing(null), []);
  useFollow({ model, wrapper, peers, following, stop: stopFollow });
  useEffect(() => {
    if (model && closed) model.editingEnabled.value = false;
  }, [model, closed]);
  if (problem && !room)
    return (
      <section className="room-message-page">
        <h1 className="page-title">{t("room.titleFallback")}</h1>
        <p role="alert">{t(problem)}</p>
        <a className="btn btn-text" href="/room">
          {t("room.backToStart")}
        </a>
      </section>
    );
  if (!room)
    return (
      <p className="room-quiet" role="status">
        {t("room.loading")}
      </p>
    );
  const mine = memberMap.get(me);
  const owner = room.ownerId === me;
  const editor = owner || mine?.role === "editor";
  const levelId = model ? roots(model.doc).meta.get("levelId") : null;
  const online = new Set(peers.map((peer) => peer.presence.user));
  const command = (value: Parameters<NonNullable<typeof provider>["sendRoomCommand"]>[0]) => {
    try {
      provider?.sendRoomCommand(value);
    } catch {
      setNotice("room.run.offline");
    }
  };
  const leave = async () => {
    const response = owner
      ? await api.DELETE("/v1/rooms/{id}", {
          ...mutation,
          params: { ...mutation.params, path: { id } },
        })
      : await api.DELETE("/v1/rooms/{id}/members/me", {
          ...mutation,
          params: { ...mutation.params, path: { id } },
        });
    if (response.response.ok) location.assign("/room");
    else setNotice("room.leaveFailed");
  };
  const chatPanel = (
    <Chat
      roomId={room.id}
      me={me}
      members={memberMap}
      messages={chat}
      closed={closed || left}
      canSend={!left}
      add={(message) => setChat((old) => mergeChat(old, [message]))}
      t={t}
      locale={locale}
    />
  );
  const status = left
    ? t("room.left")
    : closed
      ? t("room.closed")
      : state === "read-only"
        ? t("room.readOnly")
        : state === "connected"
          ? null
          : state === "closed"
            ? t("room.syncClosed")
            : t("room.connecting");
  return (
    <div className="room">
      <header className="room-head">
        <div className="room-heading">
          <h1 className="page-title room-title">{room.title}</h1>
          {status && (
            <p className="room-quiet" role="status">
              {status}
            </p>
          )}
        </div>
        <div className="room-people">
          <ul className="room-members" aria-label={t("room.members")}>
            {members.map((member) => {
              const self = member.userId === me;
              const here = self || online.has(member.userId);
              return (
                <li
                  key={member.userId}
                  className={here ? "room-member" : "room-member room-member-away"}
                >
                  {self ? (
                    <span className="room-member-self">
                      <TraceAvatar id={member.userId} />
                      <span className="sr-only">
                        {t("room.memberYou", { handle: member.handle })}
                      </span>
                    </span>
                  ) : (
                    <button
                      type="button"
                      className="room-member-button"
                      aria-pressed={following === member.userId}
                      disabled={!here}
                      title={member.handle}
                      onClick={() =>
                        setFollowing((old) => (old === member.userId ? null : member.userId))
                      }
                    >
                      <TraceAvatar id={member.userId} />
                      <span className="sr-only">
                        {t(here ? "room.follow" : "room.away", { handle: member.handle })}
                      </span>
                    </button>
                  )}
                  <span className="room-member-dot" aria-hidden="true" />
                </li>
              );
            })}
          </ul>
          <p className="room-count tabular" aria-hidden="true">
            {members.length}/{room.maxMembers}
          </p>
        </div>
      </header>
      <div className="room-bar">
        <p className="room-driver">
          <span className="room-driver-who">
            {driver ? (
              <TraceAvatar id={driver} />
            ) : (
              <span className="room-driver-none" aria-hidden="true" />
            )}
            {driver
              ? t(driver === me ? "room.driver.you" : "room.driver.other", {
                  handle: handles.get(driver) ?? t("room.chat.formerMember"),
                })
              : t("room.driver.none")}
          </span>{" "}
          <span className="room-run" data-tone={runTone(run)}>
            <RunGlyph tone={runTone(run)} />
            {runLine(run, t)}
          </span>
        </p>
        <div className="room-actions">
          {following && (
            <button type="button" className="btn btn-text" onClick={stopFollow}>
              {t("room.stopFollow", { handle: handles.get(following) ?? "" })}
            </button>
          )}
          {editor && !closed && !left && state === "connected" && (
            <>
              {!driver && (
                <button
                  type="button"
                  className="btn btn-text"
                  onClick={() => command({ type: "take_control" })}
                >
                  {t("room.driver.take")}
                </button>
              )}
              {driver === me && typeof levelId === "string" && run?.status !== "running" && (
                <button
                  type="button"
                  className="btn btn-primary room-run-start"
                  onClick={() => command({ type: "start", data: { levelRef: levelId } })}
                >
                  <Icon name="run" />
                  {t("room.run.start")}
                </button>
              )}
              {driver === me && run?.status === "running" && (
                <button
                  type="button"
                  className="btn btn-text"
                  onClick={() => command({ type: "pause" })}
                >
                  {t("room.run.pause")}
                </button>
              )}
              {driver === me && (
                <button
                  type="button"
                  className="btn btn-text"
                  onClick={() => command({ type: "release_control" })}
                >
                  {t("room.driver.release")}
                </button>
              )}
            </>
          )}
          {owner && !closed && (
            <button type="button" className="btn btn-text" onClick={() => setSheet("invite")}>
              {t("room.invite.open")}
            </button>
          )}
          {!wide && (
            <button type="button" className="btn btn-text" onClick={() => setSheet("chat")}>
              {t("room.chat.open", { count: chat.length })}
            </button>
          )}
        </div>
      </div>
      {notice && (
        <p className="room-quiet" role="status">
          {t(notice)}
        </p>
      )}
      <div className="room-layout">
        <div className="room-board" ref={wrapper}>
          {model ? (
            <>
              <BoardControls
                model={model}
                save={async () => {}}
                title={room.title}
                labels={labels}
                primaryActions={false}
                fileMenu={() => null}
                linkLock={roomLinkLock(model)}
              />
              <Cursors model={model} wrapper={wrapper} peers={peers} handles={handles} />
            </>
          ) : (
            <p className="room-quiet" role={failed ? "alert" : "status"}>
              {t(failed ? "room.boardFailed" : "room.boardOpening")}
            </p>
          )}
        </div>
        {wide && <aside className="room-side">{chatPanel}</aside>}
      </div>
      <div className="room-foot">
        {confirm ? (
          <p className="room-confirm">
            {t(owner ? "room.closeAsk" : "room.leaveAsk")}{" "}
            <button type="button" className="btn btn-text room-danger" onClick={() => void leave()}>
              {t(owner ? "room.closeYes" : "room.leaveYes")}
            </button>
            <button type="button" className="btn btn-text" onClick={() => setConfirm(false)}>
              {t("room.keep")}
            </button>
          </p>
        ) : (
          !closed &&
          !left && (
            <button
              type="button"
              className="btn btn-text room-danger"
              onClick={() => setConfirm(true)}
            >
              {t(owner ? "room.close" : "room.leave")}
            </button>
          )
        )}
        {!owner && <ReportButton target={{ subjectKind: "room", subjectId: room.id }} />}
      </div>
      {sheet === "chat" && !wide && (
        <Sheet title={t("room.chat.title")} onClose={() => setSheet(null)} className="room-sheet">
          {chatPanel}
        </Sheet>
      )}
      {sheet === "invite" && <InviteSheet roomId={room.id} close={() => setSheet(null)} t={t} />}
    </div>
  );
}

export default function RoomApp({
  levels,
  worlds,
}: {
  levels: readonly LevelOption[];
  worlds: readonly WorldOption[];
}) {
  const { t, locale } = useMessages();
  const player = usePlayer();
  const [ready, setReady] = useState(false);
  const [signIn, setSignIn] = useState(0);
  const signInButton = useRef<HTMLButtonElement>(null);
  const id = useMemo(() => roomIdFrom(location.pathname), []);
  useEffect(() => {
    void loadPlayer().finally(() => setReady(true));
  }, []);
  if (!ready) return null;
  if (!player)
    return (
      <section className="room-guest">
        <header>
          <h1 className="page-title">{t(id ? "room.titleFallback" : "room.create.pageTitle")}</h1>
          <p className="page-lead">{t("room.description")}</p>
        </header>
        <div className="room-guest-card">
          <AccountControl
            external={{ request: signIn, returnFocus: () => signInButton.current?.focus() }}
            recovery={false}
            managePlayer={false}
          />
          <span className="room-mark" aria-hidden="true">
            <Icon name="lock" />
          </span>
          <p className="room-guest-line">{t("room.guest")}</p>
          <p className="room-quiet">{t("room.create.lead")}</p>
          <button
            ref={signInButton}
            type="button"
            className="btn btn-primary"
            onClick={() => setSignIn((value) => value + 1)}
          >
            {t("room.signIn")}
          </button>
        </div>
      </section>
    );
  if (!id)
    return (
      <section className="room-start">
        <header>
          <h1 className="page-title">{t("room.create.pageTitle")}</h1>
          <p className="page-lead">{t("room.description")}</p>
        </header>
        <CreateRoom levels={levels} worlds={worlds} t={t} />
      </section>
    );
  return <RoomView id={id} me={player.id} t={t} locale={locale} />;
}
