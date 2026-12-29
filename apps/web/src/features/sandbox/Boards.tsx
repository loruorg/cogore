import { useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { accountsEnabled } from "../../lib/features";
import { type Translate, useMessages } from "../../lib/i18n";
import { boardSyncStatus, syncClosedBoards } from "../../state/board-sync";
import {
  boardAccount,
  boardError,
  createSavedBoard,
  deleteSavedBoard,
  savedBoards,
} from "../../state/boards";
import type { SavedBoard } from "../../state/local";
import { usePlayer } from "../../state/player";
import { boardDay, boardName, nextBoardTitle } from "./board-title";
import "./sandbox.css";

const clockTime = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit" });

/** "today at 14:32", "5 Oct at 09:10", or "5 Oct 2025" for older years. */
function edited(t: Translate, value: string, now = new Date()) {
  const date = new Date(value);
  if (Number.isNaN(date.valueOf())) return "";
  if (date.toDateString() === now.toDateString())
    return t("boards.today", { time: clockTime.format(date) });
  if (date.getFullYear() !== now.getFullYear())
    return t("boards.dayYear", { day: boardDay(date), year: date.getFullYear() });
  return t("boards.dayTime", { day: boardDay(date), time: clockTime.format(date) });
}

export default function Boards() {
  const { t } = useMessages();
  // The loader reads the words here, so loading them does not reload the boards.
  const words = useRef<Translate>(t);
  words.current = t;
  const userId = usePlayer()?.id;
  const [boards, setBoards] = useState<SavedBoard[]>([]);
  const [ready, setReady] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [search, setSearch] = useState("");
  const [remove, setRemove] = useState<string | null>(null);
  const [syncState, setSyncState] = useState(boardSyncStatus);
  useEffect(() => {
    let current = true;
    let refreshing = false;
    let account: string | null | undefined = userId;
    const refresh = async (sync = true) => {
      if (refreshing) return;
      refreshing = true;
      try {
        if (sync || account === undefined) account = userId ?? (await boardAccount());
        if (current) {
          setBoards(await savedBoards(account, false));
          setReady(true);
        }
        if (sync) await syncClosedBoards();
        let entries: SavedBoard[];
        try {
          entries = await savedBoards(account);
          if (current) setError("");
        } catch {
          entries = await savedBoards(account, false);
          if (current) setError(words.current("boards.onlineFailed"));
        }
        if (current) {
          setBoards(entries);
          setReady(true);
        }
      } finally {
        refreshing = false;
      }
    };
    const failed = (cause: unknown) => {
      if (current) setError(boardError(cause));
    };
    const online = () => void refresh().catch(failed);
    const synced = () => {
      if (!current) return;
      const status = boardSyncStatus();
      setSyncState(status);
      if (!status.working) void refresh(false).catch(failed);
    };
    online();
    window.addEventListener("online", online);
    document.addEventListener("cogore:boards-sync", synced);
    return () => {
      current = false;
      window.removeEventListener("online", online);
      document.removeEventListener("cogore:boards-sync", synced);
    };
  }, [userId]);
  // Boards with no real title get a number by age, so the oldest is Board 1.
  const names = useMemo(() => {
    const byAge = [...boards].sort((a, b) => a.updatedAt.localeCompare(b.updatedAt));
    return new Map(
      byAge.map((board, index) => [board.id, boardName(board.title, index + 1, board.updatedAt)]),
    );
  }, [boards]);
  const nameOf = (board: SavedBoard) => names.get(board.id) ?? board.title;
  const query = search.trim().toLowerCase();
  const shown = boards.filter((board) => nameOf(board).toLowerCase().includes(query));
  const keep = (id: string) => {
    setRemove(null);
    requestAnimationFrame(() =>
      document.querySelector<HTMLElement>(`[data-delete="${CSS.escape(id)}"]`)?.focus(),
    );
  };
  return (
    <div className="boards">
      <div className="boards-intro">
        <div>
          <h1 className="page-title">{t("boards.title")}</h1>
          <p className="page-lead">
            {accountsEnabled ? t("boards.leadAccount") : t("boards.leadLocal")}
          </p>
        </div>
        <button
          className="btn btn-primary"
          type="button"
          disabled={!ready || busy}
          onClick={() => {
            setBusy(true);
            void createSavedBoard(nextBoardTitle(boards.map((board) => board.title)))
              .then((board) => {
                location.href = `/sandbox#${board.id}`;
              })
              .catch((cause) => {
                setError(boardError(cause));
                setBusy(false);
              });
          }}
        >
          <Icon name="plus" />
          {t("boards.new")}
        </button>
      </div>
      {ready && boards.length > 1 && (
        <label className="boards-search">
          <span className="sr-only">{t("boards.find")}</span>
          <input
            type="search"
            autoCorrect="off"
            enterKeyHint="search"
            placeholder={t("boards.find")}
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
        </label>
      )}
      {error && (
        <p className="boards-note" role="alert">
          {error}
        </p>
      )}
      {accountsEnabled && (syncState.working || syncState.failed) && (
        <p className="boards-note" role="status" aria-label={t("boards.syncLabel")}>
          {syncState.working ? t("boards.syncing") : t("boards.syncFailed")}
        </p>
      )}
      {!ready && (
        <p className="boards-note" role="status">
          {t("boards.opening")}
        </p>
      )}
      {ready && !boards.length && (
        <div className="boards-empty">
          <svg viewBox="0 0 156 64" aria-hidden="true" focusable="false">
            <path className="sandbox-empty-link" d="M44 32H56M100 32H112" />
            {[4, 56, 112].map((x) => (
              <g key={x} transform={`translate(${x} 12)`}>
                <rect className="sandbox-empty-box" width="40" height="40" rx="8" />
                <rect className="sandbox-empty-glyph" x="8" y="9" width="7" height="7" rx="2" />
                <path className="sandbox-empty-text" d="M19 12.5H32M8 25H26" />
              </g>
            ))}
          </svg>
          <h2>{t("boards.emptyTitle")}</h2>
          <p>{t("boards.emptyText")}</p>
          <a className="btn btn-text" href="/sandbox">
            {t("boards.openSandbox")}
          </a>
        </div>
      )}
      {ready && !!boards.length && !shown.length && (
        <p className="boards-note">{t("boards.noMatch")}</p>
      )}
      {!!shown.length && (
        <ul className="boards-list">
          {shown.map((board, index) => {
            const name = nameOf(board);
            return (
              <li
                key={board.id}
                className="board-row"
                data-confirm={remove === board.id || undefined}
                style={{ "--i": Math.min(index, 12) } as React.CSSProperties}
              >
                <a className="board-row-link" href={`/sandbox#${board.id}`}>
                  <span className="board-row-mark" aria-hidden="true">
                    <Icon name="board" />
                  </span>
                  <span className="board-row-name">{name}</span>
                  <span className="board-row-meta">
                    <span className="board-row-where">
                      {board.ownerId ? t("boards.account") : t("boards.device")}
                    </span>
                    <span className="tabular">
                      {t("boards.edited", { time: edited(t, board.updatedAt) })}
                    </span>
                  </span>
                </a>
                {remove === board.id ? (
                  <div className="board-row-confirm">
                    <p>{board.ownerId ? t("boards.deleteAccount") : t("boards.deleteDevice")}</p>
                    <button
                      className="btn btn-text board-row-delete"
                      type="button"
                      disabled={busy}
                      onClick={() => {
                        setBusy(true);
                        setError("");
                        void deleteSavedBoard(board)
                          .then(() => {
                            setBoards((old) => old.filter((entry) => entry.id !== board.id));
                            setRemove(null);
                          })
                          .catch((cause) => setError(boardError(cause)))
                          .finally(() => setBusy(false));
                      }}
                    >
                      {t("boards.deleteBoard")}
                    </button>
                    <button
                      className="btn btn-text"
                      type="button"
                      disabled={busy}
                      // biome-ignore lint/a11y/noAutofocus: Focus moves to the safe choice when the question opens.
                      autoFocus
                      onClick={() => keep(board.id)}
                    >
                      {t("boards.keep")}
                    </button>
                  </div>
                ) : (
                  <button
                    className="btn btn-text"
                    type="button"
                    data-delete={board.id}
                    aria-label={t("boards.deleteNamed", { name })}
                    onClick={() => setRemove(board.id)}
                  >
                    {t("boards.delete")}
                  </button>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
