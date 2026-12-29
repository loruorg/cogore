import {
  type BoardFile,
  type BoardMeta,
  canonicalizeBoard,
  createDocument,
  exportDocument,
  importDocument,
  type openLocalBoard,
  roots,
} from "@cogore/board";
import { afterEach, describe, expect, it, vi } from "vitest";
import { board, challenge, progress, scope, view } from "./account/fixtures.test-support";
import { AccountError, type AccountView, type GuestConsent } from "./account/types";
import { createAccountDraft } from "./draft";
import type { ChallengeProgress } from "./progress";

type BoardDoc = ReturnType<typeof createDocument>;
const documents = new Set<BoardDoc>();
afterEach(() => {
  for (const doc of documents) doc.destroy();
  documents.clear();
});
const track = (doc: BoardDoc) => {
  documents.add(doc);
  return doc;
};
const initial = canonicalizeBoard(board);

function metadata(stageId: string): Partial<BoardMeta> {
  return {
    levelId: challenge.stages[stageId]?.spec.id,
    stageId,
    seed: challenge.stages[stageId]?.spec.seed,
    title: "Account stage",
  };
}

function sourceDocument(stageId: string) {
  const doc = createDocument(initial, { ...metadata(stageId), hintTier: 3 });
  const file = exportDocument(doc);
  doc.destroy();
  const { meta, nodes, links } = file.snapshot;
  meta.title = "Guest draft";
  meta.routing = "orthogonal";
  meta.futureDisplaySetting = { enabled: true };
  nodes.draftNote001 = {
    kind: "note",
    type: "note",
    x: 80,
    y: 500,
    w: 120,
    h: 64,
    parent: null,
    z: "00000100",
    locked: false,
    v: 1,
    label: "Check retry delay",
    props: { color: "copper", future: { visible: true } },
  };
  const queue = nodes.wqQueue00001;
  if (!queue) throw new Error("Missing queue fixture.");
  queue.label = "Draft queue";
  queue.x = 352;
  queue.portSides = { in: "top" };
  queue.props.capacityJobs = 21;
  const link = links.wqInput00001;
  if (!link) throw new Error("Missing link fixture.");
  link.label = "Draft route";
  link.lane = 2;
  link.waypoints = [{ x: 240, y: 280 }];
  return track(importDocument(file));
}

function emptyDocument() {
  const doc = track(createDocument());
  roots(doc).meta.clear();
  return doc;
}

type LocalBoard = Awaited<ReturnType<typeof openLocalBoard>>;
type Handle = LocalBoard & { kind: "source" | "destination"; closes: number };

/** This adapter tests the helper contract. Browser tests cover real IndexedDB locks and writes. */
function harness(value: ChallengeProgress = progress(0)) {
  const stageId = challenge.spec.stages[value.stages.length]?.id ?? "final";
  const adopted = view(value);
  adopted.attempt.guestAttemptId = value.attemptId;
  adopted.attempt.guestDraftStage = value.stages.length;
  const state = {
    current: adopted as AccountView | null,
    guest: structuredClone(value) as ChallengeProgress | null,
    consent: {
      ownerId: scope.ownerId,
      attemptId: value.attemptId,
      allowed: true,
    } as GuestConsent | null,
    owner: scope.ownerId,
    held: false,
    source: sourceDocument(stageId),
    destination: undefined as BoardFile | undefined,
    sourceClose: undefined as (() => void | Promise<void>) | undefined,
    destinationOpen: undefined as (() => void | Promise<void>) | undefined,
    sourceOpenError: undefined as Error | undefined,
    destinationSaveError: undefined as Error | undefined,
  };
  const handles: Handle[] = [];
  const calls: { id: string; seed: boolean }[] = [];
  let locked = false;
  const store = {
    view: vi.fn(async () => {
      expect(locked).toBe(true);
      return structuredClone(state.current);
    }),
    guest: vi.fn(async () => {
      expect(locked).toBe(true);
      return structuredClone(state.guest);
    }),
    consent: vi.fn(async () => {
      expect(locked).toBe(true);
      return structuredClone(state.consent);
    }),
  };
  const guard = {
    async lock<T>(action: () => Promise<T>) {
      expect(locked).toBe(false);
      locked = true;
      try {
        return await action();
      } finally {
        locked = false;
      }
    },
    async owner(owner: string) {
      expect(locked).toBe(true);
      if (state.held) throw new AccountError("held");
      if (state.owner !== owner) throw new AccountError("changed");
    },
  };
  const open: typeof openLocalBoard = async (id, seedBoard, meta, seed = true, seedFrom) => {
    expect(locked).toBe(true);
    calls.push({ id, seed });
    const kind = seed ? "destination" : "source";
    if (kind === "source" && state.sourceOpenError) throw state.sourceOpenError;
    let doc = emptyDocument();
    const handle: Handle = {
      kind,
      doc,
      closes: 0,
      save: vi.fn(async () => {}),
      destroy: vi.fn(async () => {
        handle.closes++;
        doc.destroy();
        if (kind === "source") await state.sourceClose?.();
      }),
    };
    handles.push(handle);
    try {
      if (kind === "source") {
        const source = roots(state.source);
        if (source.meta.size || source.nodes.size || source.links.size) {
          doc.destroy();
          doc = track(importDocument(exportDocument(state.source)));
          handle.doc = doc;
        }
      } else {
        const file = state.destination ?? (await seedFrom?.());
        doc.destroy();
        doc = track(file ? importDocument(file) : createDocument(seedBoard, meta));
        handle.doc = doc;
        if (state.destinationSaveError) throw state.destinationSaveError;
        state.destination = exportDocument(doc);
        await state.destinationOpen?.();
      }
      return handle;
    } catch (error) {
      await handle.destroy();
      throw error;
    }
  };
  const openDraft = createAccountDraft({ store, guard, open });
  return {
    state,
    store,
    calls,
    handles,
    stageId,
    openDraft,
    run: () => openDraft(scope, value, stageId, initial, metadata(stageId)),
  };
}

describe("account challenge draft transfer", () => {
  it.each([0, 1])("preserves all draft data and hints at stage index %i", async (index) => {
    const test = harness(progress(index));
    const expected = exportDocument(test.state.source);
    const local = await test.run();
    expect(exportDocument(local.doc)).toEqual(expected);
    expect(local.doc.clientID).not.toBe(test.state.source.clientID);
    expect(test.calls).toEqual([
      {
        id: `challenge-account:${scope.ownerId}:test-v1:${test.state.guest?.attemptId}:${test.stageId}`,
        seed: true,
      },
      {
        id: `challenge:test-v1:${test.state.guest?.attemptId}:${test.stageId}`,
        seed: false,
      },
    ]);
    expect(test.handles.find((handle) => handle.kind === "source")?.closes).toBe(1);
    roots(local.doc).meta.set("hintTier", 1);
    roots(local.doc).nodes.delete("draftNote001");
    expect(exportDocument(test.state.source)).toEqual(expected);
    await local.destroy();
    expect(test.handles.every((handle) => handle.closes === 1)).toBe(true);
  });

  it("keeps an existing account draft without guest or consent access", async () => {
    const test = harness();
    const existing = sourceDocument(test.stageId);
    roots(existing).meta.set("title", "Existing account draft");
    roots(existing).meta.set("hintTier", 1);
    test.state.destination = exportDocument(existing);
    test.state.guest = null;
    test.state.consent = null;
    const local = await test.run();
    expect(exportDocument(local.doc)).toEqual(exportDocument(existing));
    expect(test.store.guest).not.toHaveBeenCalled();
    expect(test.store.consent).not.toHaveBeenCalled();
    expect(test.calls).toHaveLength(1);
    await local.destroy();
  });

  it.each(["missing", "reset"])("opens a later account stage with a %s guest", async (kind) => {
    const test = harness(progress(1));
    if (test.state.current) test.state.current.attempt.guestDraftStage = 0;
    test.state.guest = kind === "missing" ? null : progress(0);
    test.state.consent = null;
    const local = await test.run();
    expect(roots(local.doc).meta.get("title")).toBe("Account stage");
    expect(roots(local.doc).nodes.has("draftNote001")).toBe(false);
    expect(test.store.guest).not.toHaveBeenCalled();
    expect(test.store.consent).not.toHaveBeenCalled();
    await local.destroy();
  });

  it("requires durable guest origin before copying a draft", async () => {
    const test = harness();
    if (test.state.current) test.state.current.attempt.guestAttemptId = null;
    const local = await test.run();
    expect(roots(local.doc).meta.get("title")).toBe("Account stage");
    expect(test.store.guest).not.toHaveBeenCalled();
    expect(test.store.consent).not.toHaveBeenCalled();
    await local.destroy();
  });

  it("keeps legacy adoption safe when the stage marker is absent", async () => {
    const test = harness();
    if (test.state.current) delete test.state.current.attempt.guestDraftStage;
    const local = await test.run();
    expect(exportDocument(local.doc)).toEqual(exportDocument(test.state.source));
    await local.destroy();
    test.state.destination = undefined;
    test.state.guest = null;
    await expect(test.run()).rejects.toMatchObject({ code: "changed" });
    expect(test.handles.every((handle) => handle.closes === 1)).toBe(true);
  });

  it("requires exact guest progress before reading an adopted draft", async () => {
    const test = harness(progress(1));
    const guest = test.state.guest;
    const passed = guest?.stages[0];
    if (!passed) throw new Error("Missing passed stage fixture.");
    passed.hintTier = 1;
    await expect(test.run()).rejects.toMatchObject({ code: "changed" });
    expect(test.store.consent).not.toHaveBeenCalled();
    expect(test.calls).toHaveLength(1);
    expect(test.handles.every((handle) => handle.closes === 1)).toBe(true);
  });

  it("keeps an absent legacy hint absent without changing the copied file", async () => {
    const test = harness();
    roots(test.state.source).meta.delete("hintTier");
    const local = await test.run();
    expect(exportDocument(local.doc)).toEqual(exportDocument(test.state.source));
    expect(roots(local.doc).meta.has("hintTier")).toBe(false);
    await local.destroy();
  });

  it("uses the accepted board if the guest document is empty", async () => {
    const test = harness();
    test.state.source = emptyDocument();
    const local = await test.run();
    expect(roots(local.doc).meta.get("title")).toBe("Account stage");
    expect(test.store.consent).toHaveBeenCalledTimes(2);
    expect(test.handles.find((handle) => handle.kind === "source")?.closes).toBe(1);
    await local.destroy();
  });

  it.each([
    ["hintTier", -1],
    ["hintTier", 4],
    ["hintTier", 1.5],
    ["hintTier", "2"],
    ["hintTier", null],
    ["hintTier", Number.NaN],
    ["schema", 2],
    ["catalogVersion", "old"],
    ["priceTable", "old"],
    ["seed", "wrong"],
    ["levelId", "wrong"],
    ["stageId", "wrong"],
  ])("rejects invalid source metadata %s=%s and closes both handles", async (key, value) => {
    const test = harness();
    roots(test.state.source).meta.set(key as string, value);
    await expect(test.run()).rejects.toMatchObject({ code: "invalid" });
    expect(test.state.destination).toBeUndefined();
    expect(test.handles).toHaveLength(2);
    expect(test.handles.every((handle) => handle.closes === 1)).toBe(true);
  });

  it.each(["missing", "denied", "owner", "attempt"])(
    "rejects %s consent before opening the source document",
    async (kind) => {
      const test = harness();
      if (kind === "missing") test.state.consent = null;
      else if (test.state.consent) {
        if (kind === "denied") test.state.consent.allowed = false;
        if (kind === "owner") test.state.consent.ownerId = "owner-b";
        if (kind === "attempt") test.state.consent.attemptId = crypto.randomUUID();
      }
      await expect(test.run()).rejects.toMatchObject({ code: "held" });
      expect(test.calls).toHaveLength(1);
      expect(test.handles[0]?.closes).toBe(1);
      expect(test.state.destination).toBeUndefined();
    },
  );

  it.each(["owner", "hold", "fence", "progress", "origin", "stage", "guest", "consent", "history"])(
    "rejects a %s change during the guest read and closes all handles",
    async (kind) => {
      const test = harness();
      test.state.sourceClose = () => {
        const current = test.state.current;
        if (kind === "owner") test.state.owner = "owner-b";
        if (kind === "hold") test.state.held = true;
        if (kind === "fence" && current) current.active.generation = crypto.randomUUID();
        if (kind === "progress" && current) current.attempt.progress.revision++;
        if (kind === "origin" && current) current.attempt.guestAttemptId = null;
        if (kind === "stage" && current) current.attempt.guestDraftStage = 1;
        if (kind === "guest") test.state.guest = progress(0);
        if (kind === "consent" && test.state.consent) test.state.consent.allowed = false;
        if (kind === "history" && current) current.attempt.historical = true;
      };
      await expect(test.run()).rejects.toMatchObject({
        code: kind === "hold" ? "held" : kind === "history" ? "history" : "changed",
      });
      expect(test.state.destination).toBeUndefined();
      expect(test.handles).toHaveLength(2);
      expect(test.handles.every((handle) => handle.closes === 1)).toBe(true);
    },
  );

  it("closes the returned account handle if the owner changes after open", async () => {
    const test = harness();
    test.state.destinationOpen = () => {
      test.state.owner = "owner-b";
    };
    await expect(test.run()).rejects.toMatchObject({ code: "changed" });
    expect(test.handles.every((handle) => handle.closes === 1)).toBe(true);
  });

  it.each(["source open", "source close", "destination save"])(
    "propagates a %s failure and closes acquired handles",
    async (kind) => {
      const test = harness();
      const error = new Error(`${kind} failed`);
      if (kind === "source open") test.state.sourceOpenError = error;
      if (kind === "source close")
        test.state.sourceClose = () => {
          throw error;
        };
      if (kind === "destination save") test.state.destinationSaveError = error;
      await expect(test.run()).rejects.toBe(error);
      expect(test.state.destination).toBeUndefined();
      expect(test.handles.every((handle) => handle.closes === 1)).toBe(true);
    },
  );

  it("rejects wrong stage and final boards before opening a document", async () => {
    const test = harness();
    await expect(test.openDraft(scope, progress(0), "wrong", initial, {})).rejects.toMatchObject({
      code: "invalid",
    });
    for (const final of ["none", "pending", "passed", "failed"] as const)
      await expect(
        test.openDraft(scope, progress(6, final), "final", initial, {}),
      ).rejects.toMatchObject({ code: "invalid" });
    expect(test.calls).toHaveLength(0);
  });

  it("rejects changed or historical account progress before opening a document", async () => {
    const test = harness();
    if (test.state.current) test.state.current.attempt.progress.revision++;
    await expect(test.run()).rejects.toMatchObject({ code: "changed" });
    if (test.state.current) test.state.current.attempt.historical = true;
    await expect(test.run()).rejects.toMatchObject({ code: "history" });
    expect(test.calls).toHaveLength(0);
  });
});
