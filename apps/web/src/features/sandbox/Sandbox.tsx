import { type ConnectionState, createSyncProvider } from "@cogore/api-client/sync";
import {
  BoardModel,
  LOCAL,
  openLocalBoard,
  roots,
  simulationSnapshot,
  syncUpdate,
} from "@cogore/board";
import type { PartSpec, PriceTable } from "@cogore/schema";
import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { Icon } from "../../components/Icon";
import { ApiError, api, mutation, result } from "../../lib/api";
import { accountsEnabled } from "../../lib/features";
import { feedback } from "../../lib/feedback";
import { type MessageKey, type Translate, useMessages } from "../../lib/i18n";
import { holdOpenBoard, syncClosedBoards, updateSavedBoard } from "../../state/board-sync";
import { boardAccount, boardError, defaultBoard, findSavedBoard } from "../../state/boards";
import { localDB, type SavedBoard } from "../../state/local";
import { type BoardApi, BoardControls } from "../board/Board";
import { boardLabels } from "../board/labels";
import { Inspector } from "../play/Inspector";
import { PlaySound } from "../play/PlaySound";
import { BoardFileMenu } from "./BoardFileMenu";
import { nextBoardTitle } from "./board-title";
import { Catalog } from "./Catalog";
import { SandboxSimulation } from "./Simulation";
import "./sandbox.css";
import { partTitle } from "../../lib/part-text";

type LocalBoard = Awaited<ReturnType<typeof openLocalBoard>>;
type Runtime = { model: BoardModel; local: LocalBoard; board: SavedBoard };

/** True while the board has no parts. */
function useEmptyBoard(model: BoardModel | undefined) {
  const subscribe = useCallback(
    (notify: () => void) => (model ? model.scene.revision.subscribe(() => notify()) : () => {}),
    [model],
  );
  return useSyncExternalStore(
    subscribe,
    () => (model ? model.scene.nodes.size === 0 : false),
    () => false,
  );
}

function useWide() {
  const subscribe = useCallback((notify: () => void) => {
    const query = matchMedia("(min-width: 900px)");
    query.addEventListener("change", notify);
    return () => query.removeEventListener("change", notify);
  }, []);
  return useSyncExternalStore(
    subscribe,
    () => matchMedia("(min-width: 900px)").matches,
    () => true,
  );
}

/** True while the open document is read-only (for example a newer file version). */
function useReadOnly(model: BoardModel | undefined) {
  const subscribe = useCallback(
    (notify: () => void) => (model ? model.readOnly.subscribe(() => notify()) : () => {}),
    [model],
  );
  return useSyncExternalStore(
    subscribe,
    () => model?.readOnly.peek() ?? false,
    () => false,
  );
}

function useSelected(model: BoardModel | undefined) {
  const subscribe = useCallback(
    (notify: () => void) => (model ? model.selection.subscribe(() => notify()) : () => {}),
    [model],
  );
  const ids = useSyncExternalStore(
    subscribe,
    () => model?.selection.peek(),
    () => undefined,
  );
  return ids
    ? [...ids].find((id) => model?.scene.nodes.has(id) || model?.scene.links.has(id))
    : undefined;
}

/** Three ghost parts in a row, joined by thin links. */
const ghostParts = [8, 100, 192] as const;

/**
 * An empty board, waiting for its first part: ghost parts on a faint dot grid, with one
 * slow particle on each link. Decoration only. The particles stop with reduced motion,
 * off screen and in a hidden tab.
 */
function EmptyBoard() {
  const host = useRef<HTMLDivElement>(null);
  const [paused, setPaused] = useState(false);
  useEffect(() => {
    const node = host.current;
    if (!node) return;
    let seen = true;
    const update = () => setPaused(!seen || document.visibilityState === "hidden");
    const observer = new IntersectionObserver(([entry]) => {
      seen = Boolean(entry?.isIntersecting);
      update();
    });
    observer.observe(node);
    document.addEventListener("visibilitychange", update);
    return () => {
      observer.disconnect();
      document.removeEventListener("visibilitychange", update);
    };
  }, []);
  return (
    <div ref={host} className="sandbox-empty" data-paused={paused || undefined}>
      <svg viewBox="0 0 248 112" aria-hidden="true" focusable="false">
        <defs>
          <pattern id="sandbox-empty-dots" width="12" height="12" patternUnits="userSpaceOnUse">
            <circle className="sandbox-empty-dot-grid" cx="1" cy="1" r="0.9" />
          </pattern>
          <radialGradient id="sandbox-empty-fade">
            <stop offset="0.35" stopColor="white" />
            <stop offset="1" stopColor="black" />
          </radialGradient>
          <mask id="sandbox-empty-mask">
            <rect width="248" height="112" fill="url(#sandbox-empty-fade)" />
          </mask>
        </defs>
        <rect
          width="248"
          height="112"
          fill="url(#sandbox-empty-dots)"
          mask="url(#sandbox-empty-mask)"
        />
        <path className="sandbox-empty-link" d="M56 56H100M148 56H192" />
        {ghostParts.map((x) => (
          <g key={x} className="sandbox-empty-part" transform={`translate(${x} 36)`}>
            <rect className="sandbox-empty-box" width="48" height="40" rx="9" />
            <rect className="sandbox-empty-glyph" x="9" y="10" width="8" height="8" rx="2" />
            <path className="sandbox-empty-text" d="M21 14H38M9 27H30" />
          </g>
        ))}
        <circle className="sandbox-empty-port" cx="56" cy="56" r="2" />
        <circle className="sandbox-empty-port" cx="100" cy="56" r="2" />
        <circle className="sandbox-empty-port" cx="148" cy="56" r="2" />
        <circle className="sandbox-empty-port" cx="192" cy="56" r="2" />
        <circle className="sandbox-empty-signal" cx="56" cy="56" r="2.25" />
        <circle className="sandbox-empty-signal" cx="148" cy="56" r="2.25" />
      </svg>
    </div>
  );
}

export default function Sandbox({ catalog, prices }: { catalog: PartSpec[]; prices: PriceTable }) {
  const { t, locale } = useMessages();
  // The open board must not reopen when the words load, so the loader reads them here.
  const words = useRef<Translate>(t);
  words.current = t;
  const [runtime, setRuntime] = useState<Runtime | null>(null);
  const [title, setTitle] = useState("");
  const [ownerId, setOwnerId] = useState<string | null>(null);
  const [state, setState] = useState<ConnectionState>("offline");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [simBusy, setSimBusy] = useState(false);
  const [revision, setRevision] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: The revision reopens the selected document after a hash or access change.
  useEffect(() => {
    let cancelled = false;
    let close: (() => Promise<void>) | undefined;
    const hashChange = () => setRevision((value) => value + 1);
    window.addEventListener("hashchange", hashChange);
    setRuntime(null);
    setError("");
    void (async () => {
      const id = location.hash.slice(1);
      const cached = id ? await (await localDB()).get("boards", id) : undefined;
      // Local guest work must not wait for an account service response.
      const guestBoard = !id || (cached && !cached.ownerId);
      const account = guestBoard ? null : await boardAccount();
      const board = id ? await findSavedBoard(id, account) : await defaultBoard();
      if (cancelled) return;
      setOwnerId(account);
      if (guestBoard)
        void boardAccount().then((current) => {
          if (!cancelled) setOwnerId(current);
        });
      const release = board.ownerId ? await holdOpenBoard(board.storageId) : () => {};
      if (board.ownerId)
        await updateSavedBoard(board.id, { pendingSync: true }).catch((cause) => {
          release();
          throw cause;
        });
      if (cancelled) {
        release();
        return;
      }
      // New guest boards get a numbered name. A saved document keeps its own title.
      const seedTitle =
        !id && !board.ownerId && board.title === "Sandbox"
          ? nextBoardTitle(
              (await (await localDB()).getAll("boards"))
                .filter((entry) => entry.id !== board.id)
                .map((entry) => entry.title),
            )
          : board.title;
      if (cancelled) {
        release();
        return;
      }
      const local = await openLocalBoard(
        board.storageId,
        undefined,
        { title: seedTitle },
        !board.ownerId,
      ).catch((cause) => {
        release();
        throw cause;
      });
      if (cancelled) {
        await local.destroy();
        release();
        return;
      }
      let model: BoardModel | undefined;
      let provider: ReturnType<typeof createSyncProvider> | undefined;
      let denied = false;
      const channel = new BroadcastChannel("cogore:boards");
      const removed = (id: unknown) => {
        if (id !== board.id || cancelled) return;
        denied = true;
        setRuntime(null);
        setError(words.current("sandbox.deleted"));
        void close?.();
      };
      channel.onmessage = (event) => removed(event.data?.removed);
      const localRemoved = (event: Event) => removed((event as CustomEvent<string>).detail);
      document.addEventListener("cogore:board-removed", localRemoved);
      // Opening a board is not an edit, so only a document change moves its edit time.
      const refresh = (changed: boolean) => {
        if (cancelled || denied || !roots(local.doc).meta.has("schema")) return;
        const name = String(
          roots(local.doc).meta.get("title") ?? words.current("sandbox.untitled"),
        );
        setTitle(name);
        if (!model) {
          model = new BoardModel(
            local.doc,
            new Map(catalog.map((part) => [part.id, part])),
            undefined,
            feedback,
          );
        }
        setRuntime({ model, local, board });
        if (!changed && name === board.title) return;
        board.title = name;
        if (changed) board.updatedAt = new Date().toISOString();
        void updateSavedBoard(board.id, {
          title: name,
          updatedAt: board.updatedAt,
          ...(board.ownerId ? { pendingSync: true } : {}),
        });
      };
      const update = () => refresh(true);
      const offline = () => provider?.disconnect();
      const online = () => {
        void provider?.connect().catch(() => {});
      };
      const accountChange = () => {
        // Recheck access after another page changes the account.
        if (document.visibilityState === "visible" && board.ownerId) {
          void boardAccount().then((current) => {
            if (current !== board.ownerId && !cancelled) {
              denied = true;
              provider?.disconnect();
              setRuntime(null);
              setError(words.current("sandbox.signInBoard"));
            }
          });
        }
      };
      let closing: Promise<void> | undefined;
      const closeBoard = async () => {
        channel.close();
        document.removeEventListener("cogore:board-removed", localRemoved);
        window.removeEventListener("online", online);
        window.removeEventListener("offline", offline);
        document.removeEventListener("visibilitychange", accountChange);
        local.doc.off("update", update);
        provider?.destroy();
        model?.destroy();
        try {
          await local.destroy();
        } finally {
          release();
          void syncClosedBoards();
        }
      };
      close = () => {
        closing ??= closeBoard();
        return closing;
      };
      local.doc.on("update", update);
      if (board.ownerId) {
        provider = createSyncProvider(local.doc, {
          docId: board.id,
          token: async () => {
            try {
              return result(
                await api.POST("/v1/boards/{id}/token", {
                  params: { path: { id: board.id }, header: mutation.params.header },
                }),
              );
            } catch (cause) {
              if (cause instanceof ApiError && [401, 403, 404].includes(cause.status)) {
                denied = true;
                queueMicrotask(() => provider?.disconnect());
                if (!cancelled) {
                  setRuntime(null);
                  setError(boardError(cause));
                }
              }
              throw cause;
            }
          },
          onState: (next) => {
            if (cancelled) return;
            setState(next);
          },
        });
        window.addEventListener("online", online);
        window.addEventListener("offline", offline);
        document.addEventListener("visibilitychange", accountChange);
        // An explicit denial must not expose a cached private board.
        if (navigator.onLine) await provider.connect().catch(() => {});
        refresh(false);
      } else refresh(false);
    })().catch((cause) => {
      if (cancelled) return;
      const text = boardError(cause);
      // With no accounts, a missing board can only mean it is not on this device.
      setError(
        !accountsEnabled && text.startsWith("Sign in")
          ? words.current("sandbox.notOnDevice")
          : text,
      );
    });
    return () => {
      cancelled = true;
      window.removeEventListener("hashchange", hashChange);
      void close?.();
    };
  }, [catalog, revision]);

  const empty = useEmptyBoard(runtime?.model);
  const boardApi = useRef<BoardApi | null>(null);
  const selected = useSelected(runtime?.model);
  const readOnly = useReadOnly(runtime?.model);
  const wide = useWide();
  // The sandbox board file menu names its actions in full.
  const labels = useMemo(
    () => ({
      ...boardLabels(t, locale),
      import: t("sandbox.importFile"),
      export: t("sandbox.exportFile"),
    }),
    [t, locale],
  );
  /** Phones: one sheet over the bottom of the board. Wide screens keep side panels. */
  const [sheet, setSheet] = useState<"parts" | "inspect" | null>(null);
  // An open test panel has its own main action, so Add part steps down.
  const [panelOpen, setPanelOpen] = useState(false);
  const addButton = useRef<HTMLButtonElement>(null);
  const settingsButton = useRef<HTMLButtonElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const dock = useRef<HTMLDivElement>(null);
  const focused = useRef("");
  // A new selection closes the part settings sheet. Settings open on request on phones.
  // biome-ignore lint/correctness/useExhaustiveDependencies: Only a new selection closes the settings.
  useEffect(() => {
    setSheet((value) => (value === "inspect" ? null : value));
  }, [selected]);
  // A blank board starts with one step: Add part has focus (UX-09a).
  useEffect(() => {
    if (!runtime || !empty || focused.current === runtime.board.id) return;
    focused.current = runtime.board.id;
    addButton.current?.focus();
  }, [runtime, empty]);
  // Esc closes the open sheet and gives focus back to the control that opened it.
  useEffect(() => {
    const element = dock.current;
    if (!element || !sheet) return;
    const key = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      event.preventDefault();
      event.stopPropagation();
      setSheet(null);
      // The opener of the settings sheet shows again after this render.
      requestAnimationFrame(() =>
        (sheet === "parts" ? addButton.current : settingsButton.current)?.focus(),
      );
    };
    element.addEventListener("keydown", key);
    return () => element.removeEventListener("keydown", key);
  }, [sheet]);
  // The sheet and the lines above the bar cover the bottom of the board. The camera
  // fits the part that stays free.
  // biome-ignore lint/correctness/useExhaustiveDependencies: The dock exists once the board is open.
  useEffect(() => {
    const element = dock.current;
    const host = stage.current;
    if (!element || !host) return;
    let frame = 0;
    let covered = 0;
    // The next frame applies the size, so the observer never loops in one frame. Only a
    // sheet changes the camera; the small lines above the bar only move the view controls.
    const measure = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        const sheet = element.querySelector<HTMLElement>(".sandbox-sheet")?.offsetHeight ?? 0;
        host.style.setProperty("--sandbox-dock", `${element.offsetHeight}px`);
        host.style.setProperty("--board-occluded-bottom", `${sheet}px`);
        if (sheet !== covered) {
          covered = sheet;
          boardApi.current?.refit();
        }
      });
    };
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    measure();
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  }, [runtime]);
  useEffect(() => {
    if (wide) setSheet(null);
  }, [wide]);
  const accessLocked =
    busy || (!!runtime?.board.ownerId && ["closed", "read-only"].includes(state));
  useEffect(() => {
    if (runtime) runtime.model.editingEnabled.value = !accessLocked && !simBusy;
  }, [runtime, accessLocked, simBusy]);

  async function claim() {
    if (!runtime || !ownerId || simBusy) return;
    setBusy(true);
    setError("");
    runtime.model.editingEnabled.value = false;
    try {
      await runtime.local.save();
      const response = await api.POST("/v1/boards/{id}/claim", {
        params: { path: { id: runtime.board.id }, header: mutation.params.header },
        body: {
          kind: "sandbox",
          title,
          snapshot: simulationSnapshot(runtime.local.doc),
          syncUpdateV2: syncUpdate(runtime.local.doc),
        },
      });
      if ([400, 409].includes(response.response.status)) {
        // A previous response may have been lost after the server stored this ID.
        // A fresh token proves that this same account owns the saved document.
        result(
          await api.POST("/v1/boards/{id}/token", {
            params: { path: { id: runtime.board.id }, header: mutation.params.header },
          }),
        );
      } else result(response);
      await (await localDB()).put("boards", { ...runtime.board, ownerId });
      history.replaceState(null, "", `/sandbox#${runtime.board.id}`);
      setRevision((value) => value + 1);
    } catch (cause) {
      setError(boardError(cause));
    } finally {
      runtime.model.editingEnabled.value = true;
      setBusy(false);
    }
  }
  if (!runtime)
    return (
      <div className="sandbox-loading">
        <h1>{t("sandbox.title")}</h1>
        <p role={error ? "alert" : "status"}>{error || t("sandbox.opening")}</p>
        <div className="sandbox-loading-actions">
          {error && (
            <button
              className="btn btn-text"
              type="button"
              onClick={() => setRevision((value) => value + 1)}
            >
              {t("sandbox.retry")}
            </button>
          )}
          <a className="btn btn-text" href="/boards">
            {t("sandbox.myBoards")}
          </a>
          {error && accountsEnabled && (
            <a className="btn btn-text" href="/settings#account">
              {t("sandbox.accountSettings")}
            </a>
          )}
        </div>
        <noscript>
          <p>{t("sandbox.noscript")}</p>
        </noscript>
      </div>
    );
  const closeSheet = (opener: { current: HTMLElement | null }) => {
    setSheet(null);
    requestAnimationFrame(() => opener.current?.focus());
  };
  const inspector = selected && (
    <Inspector
      key={selected}
      model={runtime.model}
      id={selected}
      fixedTopology={false}
      rename
      disabled={accessLocked || simBusy || readOnly}
      done={() => {
        if (wide) runtime.model.select([]);
        else closeSheet(settingsButton);
      }}
      failed={setError}
    />
  );
  // Parts and hosts both have settings; only parts take new connections.
  const selectedNode = selected && runtime.model.scene.nodes.has(selected) ? selected : undefined;
  const selectedPart =
    selectedNode && runtime.model.scene.nodes.get(selectedNode)?.kind === "part"
      ? selectedNode
      : undefined;
  const partLabel = (id: string) => {
    const node = runtime.model.scene.nodes.get(id);
    return node ? node.label || partTitle(t, node.type) : "";
  };
  const status = !runtime.board.ownerId
    ? t("sandbox.sync.local")
    : t(
        {
          connected: "sandbox.sync.connected",
          connecting: "sandbox.sync.connecting",
          offline: "sandbox.sync.offline",
          "read-only": "sandbox.sync.readOnly",
          closed: "sandbox.sync.closed",
        }[state] as MessageKey,
      );
  const catalogPanel = (
    <Catalog
      model={runtime.model}
      api={boardApi}
      disabled={accessLocked || simBusy || readOnly}
      connectTo={selectedPart ? partLabel(selectedPart) : undefined}
      onClose={wide ? undefined : () => closeSheet(addButton)}
    />
  );
  const sheetOpen = !wide && (sheet === "parts" || (sheet === "inspect" && Boolean(inspector)));
  return (
    <div className="sandbox-shell" data-sheet={sheetOpen ? sheet : undefined}>
      <SandboxSimulation
        key={runtime.board.id}
        model={runtime.model}
        prices={prices}
        locked={accessLocked || runtime.model.readOnly.peek()}
        onLocked={setSimBusy}
        emphasis={!empty}
        onPanel={(open) => {
          setPanelOpen(open);
          if (open) setSheet(null);
        }}
        barStart={(closePanels) => (
          <button
            ref={addButton}
            type="button"
            className={`btn ${empty && !panelOpen ? "btn-primary" : "btn-text"} sandbox-add`}
            aria-expanded={wide ? undefined : sheet === "parts"}
            disabled={accessLocked || simBusy || readOnly}
            onClick={() => {
              if (wide) {
                document
                  .querySelector<HTMLInputElement>(".sandbox-side .catalog-search input")
                  ?.focus();
                return;
              }
              closePanels();
              setSheet((value) => (value === "parts" ? null : "parts"));
            }}
          >
            <Icon name="plus" />
            {t("sandbox.addPart")}
          </button>
        )}
      >
        {(metrics, sim, running, speed) => (
          <div className="sandbox-layout">
            {wide && (
              <aside className="sandbox-side" aria-label={t("sandbox.sideLabel")}>
                <h1 className="sandbox-title">{title}</h1>
                {catalogPanel}
              </aside>
            )}
            <div className="sandbox-stage" ref={stage}>
              {!wide && <h1 className="sandbox-title">{title}</h1>}
              {empty && <EmptyBoard />}
              {selected && wide && <div className="sandbox-inspector">{inspector}</div>}
              <BoardControls
                chrome="game"
                chainAdds
                api={boardApi}
                metrics={metrics}
                trafficSource={sim}
                running={running}
                speed={speed}
                model={runtime.model}
                save={runtime.local.save}
                title={title}
                labels={labels}
                primaryActions={empty}
                toolbar={
                  <>
                    <PlaySound />
                    <a className="btn btn-text" href="/boards">
                      {t("sandbox.myBoards")}
                    </a>
                  </>
                }
                syncStatus={
                  runtime.board.ownerId && (
                    <p className="sandbox-sync" role="status" aria-label={t("sandbox.syncLabel")}>
                      {status}
                    </p>
                  )
                }
                fileMenu={(actions) => (
                  <BoardFileMenu label={t("sandbox.boardFile")}>
                    <div>
                      <label>
                        {t("sandbox.boardTitle")}
                        <input
                          aria-label={t("sandbox.boardTitle")}
                          autoComplete="off"
                          enterKeyHint="done"
                          maxLength={200}
                          disabled={
                            runtime.model.readOnly.peek() || !runtime.model.editingEnabled.peek()
                          }
                          defaultValue={title}
                          key={title}
                          onBlur={(event) => {
                            if (
                              runtime.model.readOnly.peek() ||
                              !runtime.model.editingEnabled.peek()
                            )
                              return;
                            const value = event.target.value.trim();
                            if (!value || new TextEncoder().encode(value).length > 200) {
                              event.target.value = title;
                              setError(value ? t("sandbox.titleLong") : t("sandbox.titleEmpty"));
                              return;
                            }
                            setError("");
                            runtime.local.doc.transact(
                              () => roots(runtime.local.doc).meta.set("title", value),
                              LOCAL,
                            );
                          }}
                        />
                      </label>
                      <div className="board-file-actions">
                        {!wide && (
                          // Phones have no keyboard shortcut for the command palette.
                          <button
                            type="button"
                            onClick={(event) => {
                              const menu = event.currentTarget.closest("details");
                              if (menu) menu.open = false;
                              boardApi.current?.openPanel("commands");
                            }}
                          >
                            <Icon name="inspect" />
                            {t("keys.palette.title")}
                          </button>
                        )}
                        {actions}
                      </div>
                      {accountsEnabled &&
                        !runtime.board.ownerId &&
                        (ownerId ? (
                          <button
                            className="btn btn-text"
                            type="button"
                            disabled={busy || simBusy || runtime.model.readOnly.peek()}
                            onClick={() => void claim()}
                          >
                            {busy ? t("sandbox.saving") : t("sandbox.saveAccount")}
                          </button>
                        ) : (
                          <a className="btn btn-text" href="/settings#account">
                            {t("sandbox.signInSave")}
                          </a>
                        ))}
                      {error && <p role="alert">{error}</p>}
                    </div>
                  </BoardFileMenu>
                )}
              />
              <div className="sandbox-dock">
                <div className="sandbox-dock-inner" ref={dock}>
                  {sheetOpen && (
                    <div className="sandbox-sheet" data-sheet={sheet}>
                      {sheet === "parts" ? catalogPanel : inspector}
                    </div>
                  )}
                  {!wide && !sheetOpen && selectedNode && (
                    <div className="sandbox-selection">
                      <span>
                        {t("sandbox.selected")} <strong>{partLabel(selectedNode)}</strong>
                      </span>
                      <button
                        ref={settingsButton}
                        className="btn btn-text"
                        type="button"
                        onClick={() => setSheet("inspect")}
                      >
                        <Icon name="tune" />
                        {t("sandbox.settings")}
                      </button>
                      <button
                        className="board-icon"
                        type="button"
                        aria-label={t("sandbox.clearSelection")}
                        onClick={() => runtime.model.select([])}
                      >
                        <Icon name="close" />
                      </button>
                    </div>
                  )}
                  {empty && !sheetOpen && <p className="sandbox-start">{t("sandbox.start")}</p>}
                </div>
              </div>
            </div>
          </div>
        )}
      </SandboxSimulation>
    </div>
  );
}
