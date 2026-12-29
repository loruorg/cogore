import design from "../../../../crates/cli/tests/fixtures/work-queue-v1/challenges/work-queue.ref.json";
import { canonicalizeBoard } from "../../../../packages/board/src/canonical";
import { createDocument, exportDocument, roots } from "../../../../packages/board/src/doc/document";
import { openLocalBoard } from "../../../../packages/board/src/doc/persistence";
import type { BoardFile } from "../../../../packages/board/src/doc/schema";

const board = canonicalizeBoard({
  ...design,
  parts: design.parts.map((part) => ({
    ...part,
    parent: null,
    props: Object.fromEntries(
      Object.entries(part.props).filter(([, value]) => value !== undefined),
    ),
  })),
  connections: design.connections.map((connection) => {
    if (connection.protocol !== "http2") throw new Error("Unexpected queue fixture protocol.");
    return {
      ...connection,
      protocol: connection.protocol,
      bandwidth: "auto",
      latency: "auto",
      tls: true,
      loss: 0,
      timeoutMs: 10_000,
      retries: 0,
      backoff: { kind: "exponential", baseMs: 100, maxMs: 30_000 },
      jitter: 0.2,
      pool: { maxConnections: 6, idleTimeoutMs: 30_000, keepAlive: true },
      dir: "both",
      cut: false,
    };
  }),
});
const boardId = () => `queue-draft-storage:${crypto.randomUUID()}`;
function assert(value: unknown, label: string): asserts value {
  if (!value) throw new Error(label);
}
function equal(left: unknown, right: unknown) {
  const encode = (value: unknown) =>
    JSON.stringify(value, (_key, entry: unknown) =>
      entry && typeof entry === "object" && !Array.isArray(entry)
        ? Object.fromEntries(Object.entries(entry).sort(([a], [b]) => a.localeCompare(b)))
        : entry,
    );
  return encode(left) === encode(right);
}
function sourceFile(): BoardFile {
  const doc = createDocument(board, {
    title: "Unfinished local queue",
    levelId: "work-queue-s2",
    stageId: "s2",
    seed: "42",
  });
  const file = exportDocument(doc);
  doc.destroy();
  file.snapshot.meta.hintTier = 2;
  file.snapshot.meta.routing = "orthogonal";
  file.snapshot.meta.draftMarker = "keep-display-data";
  file.snapshot.nodes.noteDraft001 = {
    kind: "note",
    type: "note",
    x: 20,
    y: 40,
    w: 180,
    h: 96,
    parent: null,
    z: "9",
    locked: false,
    v: 1,
    label: "Keep this local note",
    props: {},
  };
  const queue = Object.values(file.snapshot.nodes).find((node) => node.type === "queue.work");
  assert(queue, "The draft fixture has no queue.");
  queue.props.capacityJobs = 64;
  queue.label = "My queue draft";
  queue.portSides = { in: "left", out: "right" };
  const link = Object.values(file.snapshot.links)[0];
  assert(link, "The draft fixture has no link.");
  link.label = "Local route";
  link.waypoints = [
    { x: 100, y: 200 },
    { x: 200, y: 200 },
  ];
  link.lane = 3;
  return file;
}
async function rejects(action: () => Promise<unknown>) {
  let failed = false;
  try {
    await action();
  } catch {
    failed = true;
  }
  assert(failed, "The invalid draft operation did not reject.");
}
async function deleteClosedBoard(id: string) {
  await new Promise<void>((resolve, reject) => {
    let blocked = false;
    const timer = setTimeout(
      () =>
        reject(
          new Error(
            blocked
              ? "A draft database handle was left open."
              : "Draft database deletion did not finish.",
          ),
        ),
      2000,
    );
    const request = indexedDB.deleteDatabase(`cogore:board:${id}`);
    request.onsuccess = () => {
      clearTimeout(timer);
      resolve();
    };
    request.onerror = () => {
      clearTimeout(timer);
      reject(request.error);
    };
    // close() permits pending writes to finish before deletion can complete.
    request.onblocked = () => {
      blocked = true;
    };
  });
}

// These are real browser storage tests. They produce no native or API result proof.
export const draftCases = {
  async draftFullFile() {
    const id = boardId(),
      source = sourceFile();
    const seeded = await openLocalBoard(id, board, {}, true, async () => source);
    assert(equal(exportDocument(seeded.doc), source), "The initial copy changed display data.");
    await seeded.save();
    await seeded.destroy();
    const reopened = await openLocalBoard(id, board, {}, true, async () => {
      throw new Error("A saved draft must not read the source again.");
    });
    try {
      assert(equal(exportDocument(reopened.doc), source), "Reload changed the full board file.");
      assert(roots(reopened.doc).meta.get("hintTier") === 2, "Reload lost the hint tier.");
    } finally {
      await reopened.destroy();
      await deleteClosedBoard(id);
    }
  },
  async draftSeedOnce() {
    assert(navigator.locks, "The concurrent draft test needs browser Web Locks.");
    const id = boardId(),
      source = sourceFile();
    let release = () => {},
      entered = () => {},
      calls = 0;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    const ready = new Promise<void>((resolve) => {
      entered = resolve;
    });
    const first = openLocalBoard(id, board, {}, true, async () => {
      calls++;
      entered();
      const state = await navigator.locks.query();
      assert(
        state.held?.some((lock) => lock.name === `cogore:board:${id}:open`),
        "The source callback ran outside the destination lock.",
      );
      await gate;
      return source;
    });
    await ready;
    const second = openLocalBoard(id, board, {}, true, async () => {
      calls++;
      const replacement = sourceFile();
      replacement.snapshot.meta.hintTier = 3;
      return replacement;
    });
    try {
      const state = await navigator.locks.query();
      assert(
        state.pending?.some((lock) => lock.name === `cogore:board:${id}:open`),
        "The second destination open did not wait for the first seed.",
      );
    } finally {
      release();
    }
    const opened = await Promise.all([first, second]);
    try {
      assert(calls === 1, "Concurrent opens copied the source more than once.");
      for (const local of opened)
        assert(
          equal(exportDocument(local.doc), source),
          "A concurrent open changed the copied file.",
        );
    } finally {
      await Promise.all(opened.map((local) => local.destroy()));
      await deleteClosedBoard(id);
    }
  },
  async draftExisting() {
    const id = boardId();
    const existing = await openLocalBoard(id, board, { title: "Existing account draft" });
    roots(existing.doc).meta.set("hintTier", 1);
    const before = exportDocument(existing.doc);
    await existing.destroy();
    let calls = 0;
    const reopened = await openLocalBoard(id, board, {}, true, async () => {
      calls++;
      throw new Error("Existing account drafts must not read guest data.");
    });
    try {
      assert(calls === 0, "An existing account draft invoked the guest callback.");
      assert(equal(exportDocument(reopened.doc), before), "An existing account draft changed.");
    } finally {
      await reopened.destroy();
      await deleteClosedBoard(id);
    }
  },
  async draftPartial() {
    const id = boardId();
    const partial = await openLocalBoard(id, undefined, {}, false);
    roots(partial.doc).meta.set("title", "Partial stored input");
    await partial.destroy();
    let calls = 0;
    await rejects(() =>
      openLocalBoard(id, board, {}, true, async () => {
        calls++;
        return sourceFile();
      }),
    );
    assert(calls === 0, "A partial destination read the guest source.");
    const check = await openLocalBoard(id, undefined, {}, false);
    try {
      const saved = roots(check.doc);
      assert(
        equal(saved.meta.toJSON(), { title: "Partial stored input" }),
        "A rejected partial destination changed its metadata.",
      );
      assert(
        saved.nodes.size === 0 && saved.links.size === 0,
        "A rejected partial destination received board data.",
      );
    } finally {
      await check.destroy();
      await deleteClosedBoard(id);
    }
  },
  async draftFailureCleanup() {
    for (const failure of ["callback", "import"]) {
      const id = boardId(),
        source = sourceFile();
      await rejects(() =>
        openLocalBoard(id, board, {}, true, async () => {
          if (failure === "callback") throw new Error("Injected source read failure.");
          return { ...source, schema: -1 };
        }),
      );
      const retry = await openLocalBoard(id, board, {}, true, async () => source);
      try {
        assert(
          equal(exportDocument(retry.doc), source),
          `A valid retry failed after the ${failure} error.`,
        );
      } finally {
        await retry.destroy();
        await deleteClosedBoard(id);
      }
    }
  },
};
