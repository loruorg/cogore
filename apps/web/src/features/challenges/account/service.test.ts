import { canonicalizeBoard } from "@cogore/board/canonical";
import type { BoardSnapshot } from "@cogore/schema";
import { describe, expect, it, vi } from "vitest";
import type { ApiTypes } from "../../../lib/api";
import { type ChallengeProgress, newProgress, passStage } from "../progress";
import { checkTransition, makeEnvelopes } from "./envelopes";
import {
  board,
  challenge,
  progress,
  remote,
  replay,
  report,
  scope,
  view,
} from "./fixtures.test-support";
import { checkReplay, fromReplays, mergeProgress } from "./replay";
import { createAccountService, type Dependencies } from "./service";
import { type AccountStore, fence, mergeReceipts } from "./store";
import { type AccountTransport, TransportError } from "./transport";
import { AccountError, type AccountView, type Envelope, equal } from "./types";

function harness(saved: ChallengeProgress | null = progress()) {
  let current = saved ? view(saved) : null;
  let rows = saved ? makeEnvelopes(scope, saved, 100) : [];
  let locked = false;
  let durableOwner = scope.ownerId;
  let held = false;
  const store: AccountStore = {
    view: vi.fn(async () => structuredClone(current)),
    guest: vi.fn(async () => null),
    consent: vi.fn(async () => null),
    setConsent: vi.fn(),
    save: vi.fn<AccountStore["save"]>(
      async (_scope, next, expected, envelopes, receipts, guestAttemptId) => {
        expect(locked).toBe(true);
        if (!equal(fence(current), expected)) throw new AccountError("changed");
        const nextView = view(next);
        if (current && current.active.attemptId === next.attemptId)
          nextView.active = current.active;
        nextView.attempt.receipts = mergeReceipts(
          current?.active.attemptId === next.attemptId ? current.attempt.receipts : [],
          receipts ?? [],
        );
        nextView.attempt.guestAttemptId =
          current?.active.attemptId === next.attemptId
            ? current.attempt.guestAttemptId
            : (guestAttemptId ?? null);
        if (current?.active.attemptId === next.attemptId) {
          if (Object.hasOwn(current.attempt, "guestDraftStage"))
            nextView.attempt.guestDraftStage = current.attempt.guestDraftStage;
          else delete nextView.attempt.guestDraftStage;
        } else
          nextView.attempt.guestDraftStage =
            guestAttemptId && next.stages.length < scope.challenge.spec.stages.length
              ? next.stages.length
              : null;
        nextView.attempt.historical =
          !!current && current.active.attemptId === next.attemptId && current.attempt.historical;
        current = nextView;
        rows = [
          ...rows,
          ...envelopes.filter((entry) => !rows.some((old) => old.ordinal === entry.ordinal)),
        ];
        rows = rows.filter(
          (row) => !nextView.attempt.receipts.some((receipt) => receipt.ordinal === row.ordinal),
        );
        return structuredClone(nextView);
      },
    ),
    markHistorical: vi.fn(async (_scope, expected) => {
      expect(locked).toBe(true);
      if (!current || !equal(fence(current), expected)) throw new AccountError("changed");
      current.attempt.historical = true;
      rows = rows.map((row) => ({ ...row, status: "historical" }));
    }),
    pending: vi.fn(async () => structuredClone(rows)),
    accept: vi.fn(async (envelope, receipt) => {
      expect(locked).toBe(true);
      current?.attempt.receipts.push(receipt);
      rows = rows.filter((row) => row.id !== envelope.id);
    }),
    reject: vi.fn(async (envelope, kind) => {
      expect(locked).toBe(true);
      rows = rows.map((row) =>
        row.ordinal < envelope.ordinal
          ? row
          : { ...row, status: row.id === envelope.id ? kind : "blocked" },
      );
    }),
  };
  const transport: AccountTransport = {
    owner: vi.fn(async () => scope.ownerId),
    progress: vi.fn(async () => null),
    submit: vi.fn(
      async (envelope): Promise<ApiTypes["RunResponse"]> => ({
        id: `run-${envelope.ordinal}`,
        boardHash: "b".repeat(64),
        verified: true,
        stars: envelope.body.clientReport.stars,
        report: envelope.body.clientReport,
        percentiles: { estimated: false },
      }),
    ),
    replay: vi.fn(async (id) => {
      const envelope = rows.find((row) => `run-${row.ordinal}` === id);
      if (!envelope) throw new Error("unknown run");
      return replay(envelope, id);
    }),
  };
  const verify = vi.fn<Dependencies["verify"]>(async () => {
    expect(locked).toBe(false);
  });
  const service = createAccountService({
    store,
    transport,
    verify,
    deadline: () => new AbortController().signal,
    guard: {
      async lock(action) {
        expect(locked).toBe(false);
        locked = true;
        try {
          return await action();
        } finally {
          locked = false;
        }
      },
      async owner(owner) {
        expect(locked).toBe(true);
        if (held) throw new AccountError("held");
        if (owner !== durableOwner) throw new AccountError("changed");
      },
    },
  });
  return {
    store,
    transport,
    service,
    verify,
    rows: () => rows,
    current: () => current,
    replace: (value: AccountView | null) => {
      current = value;
    },
    owner: (value: string) => {
      durableOwner = value;
    },
    hold: () => {
      held = true;
    },
  };
}

describe("account challenge state boundaries", () => {
  it("reads checked local progress without any network call", async () => {
    const h = harness();
    expect(await h.service.read(scope)).toEqual(h.current());
    expect(h.verify).toHaveBeenCalledOnce();
    expect(h.transport.owner).not.toHaveBeenCalled();
    expect(h.transport.progress).not.toHaveBeenCalled();
  });
  it("classifies a plain native validation failure as invalid account progress", async () => {
    const h = harness();
    h.verify.mockRejectedValue(new Error("challenge.invalidProgress"));
    await expect(h.service.read(scope)).rejects.toMatchObject({ code: "invalid" });
  });
  it("rejects an owner change or a new attempt during native validation", async () => {
    for (const change of ["owner", "attempt"]) {
      const h = harness();
      h.verify.mockImplementation(async () => {
        if (change === "owner") h.owner("owner-b");
        else h.replace(view(progress()));
      });
      await expect(h.service.read(scope)).rejects.toThrow("challenge.changed");
      expect(h.store.save).not.toHaveBeenCalled();
    }
  });
  it("blocks reads and writes while sign-in completion is held", async () => {
    const h = harness();
    h.hold();
    await expect(h.service.read(scope)).rejects.toThrow("challenge.unavailable");
    await expect(h.service.start(scope)).rejects.toThrow("challenge.unavailable");
    await expect(h.service.flush(scope)).rejects.toThrow("challenge.unavailable");
    expect(h.transport.owner).not.toHaveBeenCalled();
    expect(h.store.save).not.toHaveBeenCalled();
  });
  it("requires exact owner and attempt consent before guest adoption", async () => {
    const guest = progress();
    for (const consent of [
      null,
      { ownerId: "owner-b", attemptId: guest.attemptId, allowed: true },
      { ownerId: scope.ownerId, attemptId: crypto.randomUUID(), allowed: true },
      { ownerId: scope.ownerId, attemptId: guest.attemptId, allowed: false },
    ]) {
      const h = harness(null);
      vi.mocked(h.store.guest).mockResolvedValue(guest);
      vi.mocked(h.store.consent).mockResolvedValue(consent);
      expect(await h.service.adopt(scope)).toBeNull();
      expect(h.verify).not.toHaveBeenCalled();
      expect(h.store.save).not.toHaveBeenCalled();
    }
  });
  it("copies an allowed guest attempt with no change to the guest row", async () => {
    const guest = progress(6, "pending"),
      h = harness(null);
    vi.mocked(h.store.guest).mockResolvedValue(guest);
    vi.mocked(h.store.consent).mockResolvedValue({
      ownerId: scope.ownerId,
      attemptId: guest.attemptId,
      allowed: true,
    });
    const adopted = await h.service.adopt(scope);
    expect(adopted?.attempt.progress).toEqual(guest);
    expect(h.rows()).toHaveLength(6);
    expect(h.store.setConsent).not.toHaveBeenCalled();
    expect(h.transport.submit).not.toHaveBeenCalled();
  });
  it("rechecks consent before every upload of a copied guest attempt", async () => {
    for (const allowed of [false, null]) {
      const guest = progress(2),
        h = harness(null);
      vi.mocked(h.store.guest).mockResolvedValue(guest);
      vi.mocked(h.store.consent).mockResolvedValue({
        ownerId: scope.ownerId,
        attemptId: guest.attemptId,
        allowed: true,
      });
      await h.service.adopt(scope);
      vi.mocked(h.store.consent).mockResolvedValue(
        allowed === null ? null : { ownerId: scope.ownerId, attemptId: guest.attemptId, allowed },
      );
      expect(await h.service.flush(scope)).toBe("rejected");
      expect(h.transport.submit).not.toHaveBeenCalled();
      expect(h.rows()).toHaveLength(2);
    }
  });
  it("rechecks guest consent after native validation", async () => {
    const guest = progress(),
      h = harness(null);
    vi.mocked(h.store.guest).mockResolvedValue(guest);
    vi.mocked(h.store.consent)
      .mockResolvedValueOnce({ ownerId: scope.ownerId, attemptId: guest.attemptId, allowed: true })
      .mockResolvedValue(null);
    await expect(h.service.adopt(scope)).rejects.toThrow("challenge.changed");
    expect(h.store.save).not.toHaveBeenCalled();
  });
  it("rejects a stale local completion after a reset", async () => {
    const previous = progress(),
      h = harness(previous);
    const next = passStage(previous, challenge, {
      stageId: "s2",
      board,
      report,
      inputHash: "2".repeat(64),
      hintTier: 0,
    });
    h.verify.mockImplementation(async () => {
      h.replace(view(newProgress(scope.identity)));
    });
    await expect(h.service.commit(scope, previous, next, 100)).rejects.toThrow("challenge.changed");
    expect(h.store.save).not.toHaveBeenCalled();
  });
  it("retries a lost reply with the exact stored key and body", async () => {
    const h = harness();
    vi.mocked(h.transport.submit).mockRejectedValueOnce(new TypeError("offline"));
    expect(await h.service.flush(scope)).toBe("pending");
    expect(await h.service.flush(scope)).toBe("synced");
    const calls = vi.mocked(h.transport.submit).mock.calls;
    expect(calls).toHaveLength(2);
    expect(calls[0]?.[0]).toEqual(calls[1]?.[0]);
    expect(h.current()?.attempt.receipts).toHaveLength(1);
  });
  it("keeps exact requests waiting after retryable owner, submit and replay errors", async () => {
    for (const status of [408, 429, 503])
      for (const step of ["owner", "submit", "replay"] as const) {
        const h = harness(progress(2)),
          captured = structuredClone(h.rows());
        vi.mocked(h.transport[step]).mockRejectedValueOnce(
          new TransportError(status, "request.failed"),
        );
        expect(await h.service.flush(scope)).toBe("pending");
        expect(h.rows()).toEqual(captured);
        expect(h.store.reject).not.toHaveBeenCalled();
        expect(h.store.markHistorical).not.toHaveBeenCalled();
        expect(await h.service.flush(scope)).toBe("synced");
        for (const [row] of vi.mocked(h.transport.submit).mock.calls)
          expect(row).toEqual(captured[row.ordinal - 1]);
      }
  });
  it("persists checked historical replay after a lost reply without losing immutable evidence", async () => {
    const value = progress(2),
      h = harness(value),
      captured = structuredClone(h.rows());
    vi.mocked(h.transport.submit).mockRejectedValueOnce(new TypeError("lost reply"));
    expect(await h.service.flush(scope)).toBe("pending");
    vi.mocked(h.transport.replay).mockImplementation(async (id) => ({
      ...replay(captured[0] as Envelope, id),
      current: false,
    }));
    expect(await h.service.flush(scope)).toBe("history");
    expect(h.current()?.attempt.historical).toBe(true);
    expect(h.current()?.attempt.progress).toEqual(value);
    expect(h.current()?.attempt.receipts).toEqual([]);
    expect(h.rows().map((row) => ({ ...row, status: "waiting" }))).toEqual(captured);
    expect(h.rows().every((row) => row.status === "historical")).toBe(true);
    expect(h.transport.submit).toHaveBeenCalledTimes(2);
    vi.mocked(h.transport.owner).mockRejectedValue(new TypeError("offline"));
    await expect(h.service.read(scope)).rejects.toMatchObject({ code: "history" });
    expect(h.store.accept).not.toHaveBeenCalled();
  });
  it("does not turn mismatched historical replay data into account history", async () => {
    for (const change of [
      { attemptId: "different" },
      { inputHash: "b".repeat(64) },
      { verified: "true" as unknown as boolean },
      { report: { ...report, p99Ms: 99 } },
      { board: { ...board, parts: [] } },
    ]) {
      const h = harness(),
        envelope = h.rows()[0] as Envelope;
      vi.mocked(h.transport.replay).mockResolvedValue({
        ...replay(envelope),
        current: false,
        ...change,
      });
      expect(await h.service.flush(scope)).toBe("rejected");
      expect(h.store.markHistorical).not.toHaveBeenCalled();
      expect(h.current()?.attempt.historical).toBe(false);
    }
  });
  it("rechecks exact owner and attempt before recording a historical replay", async () => {
    for (const change of ["owner", "attempt"]) {
      const h = harness(),
        envelope = h.rows()[0] as Envelope;
      vi.mocked(h.transport.replay).mockImplementation(async () => {
        if (change === "owner") h.owner("owner-b");
        else h.replace(view(progress()));
        return { ...replay(envelope), current: false };
      });
      await expect(h.service.flush(scope)).rejects.toMatchObject({ code: "changed" });
      expect(h.current()?.attempt.historical).toBe(false);
    }
  });
  it("sends six stages and one recorded final in order with exact private receipts", async () => {
    const h = harness(progress(6, "failed"));
    expect(await h.service.flush(scope)).toBe("synced");
    expect(vi.mocked(h.transport.submit).mock.calls.map(([row]) => row.ordinal)).toEqual([
      1, 2, 3, 4, 5, 6, 7,
    ]);
    expect(h.transport.replay).toHaveBeenCalledTimes(7);
    expect(h.current()?.attempt.receipts).toHaveLength(7);
    expect(h.current()?.attempt.progress.burnIn?.result?.report.pass).toBe(false);
  });
  it("never submits a pending final", async () => {
    const h = harness(progress(6, "pending"));
    expect(await h.service.flush(scope)).toBe("synced");
    expect(h.transport.submit).toHaveBeenCalledTimes(6);
    expect(h.current()?.attempt.progress.burnIn?.result).toBeNull();
  });
  it("accepts canonical server replays without changing sparse request bodies", async () => {
    const value = progress(6, "passed"),
      h = harness(value);
    const captured = structuredClone(h.rows());
    vi.mocked(h.transport.replay).mockImplementation(async (id) => {
      const envelope = captured.find((row) => `run-${row.ordinal}` === id);
      if (!envelope) throw new Error("unknown run");
      const result = replay(envelope, id);
      result.board = canonicalizeBoard(result.board as BoardSnapshot, scope.defaults);
      return result;
    });
    expect(await h.service.flush(scope)).toBe("synced");
    expect(vi.mocked(h.transport.submit).mock.calls.map(([row]) => row)).toEqual(captured);
    expect(h.current()?.attempt.progress).toEqual(value);
    expect(h.current()?.attempt.receipts).toHaveLength(7);
  });
  it("stops later stages after a server rejection or old content result", async () => {
    for (const code of ["challenge.rejected", "challenge.version"]) {
      const h = harness(progress(3));
      vi.mocked(h.transport.submit).mockRejectedValueOnce(new TransportError(409, code));
      expect(await h.service.flush(scope)).toBe(
        code === "challenge.version" ? "history" : "rejected",
      );
      expect(h.rows().map((row) => row.status)).toEqual(
        code === "challenge.version"
          ? ["historical", "historical", "historical"]
          : ["rejected", "blocked", "blocked"],
      );
      await h.service.flush(scope);
      expect(h.transport.submit).toHaveBeenCalledOnce();
    }
  });
  it("does not accept a response or replay with a changed report or identity", async () => {
    for (const kind of ["report", "hash"]) {
      const h = harness();
      if (kind === "report")
        vi.mocked(h.transport.submit).mockImplementation(async (row) => ({
          id: "run-1",
          boardHash: "b".repeat(64),
          verified: true,
          stars: 3,
          report: { ...row.body.clientReport, p99Ms: 99 },
          percentiles: { estimated: false },
        }));
      else
        vi.mocked(h.transport.replay).mockImplementation(async () => ({
          ...replay(h.rows()[0] as Envelope),
          inputHash: "b".repeat(64),
        }));
      expect(await h.service.flush(scope)).toBe("rejected");
      await h.service.flush(scope);
      expect(h.transport.submit).toHaveBeenCalledOnce();
      expect(h.store.accept).not.toHaveBeenCalled();
      expect(h.rows()).toHaveLength(1);
    }
  });
  it("rejects changed stored envelope fields before any submit", async () => {
    for (const field of ["attempt", "version", "body", "source", "hash", "final"]) {
      const h = harness(field === "final" ? progress(6, "pending") : progress());
      const row = h.rows()[0] as Envelope;
      if (field === "attempt") row.attemptId = crypto.randomUUID();
      if (field === "version") row.contentVersion = "old";
      if (field === "body") row.body.board = { ...board, parts: [] };
      if (field === "source") row.body.levelRef = "signal-01";
      if (field === "hash") row.inputHash = "b".repeat(64);
      if (field === "final") {
        row.ordinal = 7;
        row.body.levelRef = "challenge:work-queue:burn-in";
      }
      expect(await h.service.flush(scope)).toBe("rejected");
      expect(h.transport.submit).not.toHaveBeenCalled();
    }
  });
  it("restores a server conflict outside the lock before retrying later work", async () => {
    const value = progress(),
      data = remote(value),
      h = harness(value);
    vi.mocked(h.transport.submit).mockRejectedValueOnce(
      new TransportError(409, "challenge.changed"),
    );
    vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
    vi.mocked(h.transport.replay).mockResolvedValue(data.rows[0] as ApiTypes["ChallengeReplay"]);
    expect(await h.service.flush(scope)).toBe("synced");
    expect(h.transport.progress).toHaveBeenCalledOnce();
    expect(h.verify).toHaveBeenCalledOnce();
    expect(h.current()?.attempt.receipts).toHaveLength(1);
    expect(h.store.reject).not.toHaveBeenCalled();
  });
  it("propagates expired sessions from owner, submit and replay calls", async () => {
    for (const step of ["owner", "submit", "replay"] as const) {
      const h = harness();
      vi.mocked(h.transport[step]).mockRejectedValue(new TransportError(401, "auth.required"));
      await expect(h.service.flush(scope)).rejects.toMatchObject({ status: 401 });
      expect(h.store.accept).not.toHaveBeenCalled();
      expect(h.store.reject).not.toHaveBeenCalled();
      expect(h.rows()).toHaveLength(1);
    }
  });
  it("reports pending when a conflict recovery uses the last batch slot", async () => {
    const value = progress(6, "passed"),
      h = harness(value);
    const empty = { ...newProgress(scope.identity), attemptId: value.attemptId };
    vi.mocked(h.transport.submit).mockRejectedValueOnce(
      new TransportError(409, "challenge.changed"),
    );
    vi.mocked(h.transport.progress).mockResolvedValue(remote(empty).summary);
    expect(await h.service.flush(scope)).toBe("pending");
    expect(h.current()?.attempt.receipts).toHaveLength(6);
    expect(h.rows().map((row) => row.ordinal)).toEqual([7]);
  });
  it("keeps queued work when /me is offline and refuses a different server owner", async () => {
    const h = harness();
    vi.mocked(h.transport.owner).mockRejectedValueOnce(new TypeError("offline"));
    expect(await h.service.flush(scope)).toBe("pending");
    vi.mocked(h.transport.owner).mockResolvedValue("owner-b");
    await expect(h.service.flush(scope)).rejects.toThrow("challenge.changed");
    expect(h.transport.submit).not.toHaveBeenCalled();
  });
  it("restores at most seven replays with full validation outside the commit lock", async () => {
    const value = progress(6, "failed"),
      data = remote(value),
      h = harness(null);
    vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
    vi.mocked(h.transport.replay).mockImplementation(async (id) => {
      const row = data.rows.find((row) => row.runId === id);
      if (!row) throw new Error("unknown run");
      return row;
    });
    const saved = await h.service.hydrate(scope);
    expect(saved?.attempt.progress).toEqual(value);
    expect(saved?.attempt.receipts).toHaveLength(7);
    expect(h.transport.replay).toHaveBeenCalledTimes(7);
    expect(h.transport.owner).toHaveBeenCalledTimes(2);
    expect(h.verify).toHaveBeenCalledOnce();
    expect(h.transport.submit).not.toHaveBeenCalled();
  });
  it("keeps a receipt accepted while an older remote prefix is checked", async () => {
    const value = progress(2),
      h = harness(value);
    const prefix = { ...value, stages: value.stages.slice(0, 1), revision: 1 };
    const data = remote(prefix);
    vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
    vi.mocked(h.transport.replay).mockResolvedValueOnce(
      data.rows[0] as ApiTypes["ChallengeReplay"],
    );
    h.verify.mockImplementationOnce(async () => {
      expect(await h.service.flush(scope)).toBe("synced");
    });
    const restored = await h.service.hydrate(scope);
    expect(restored?.attempt.receipts.map((row) => row.ordinal)).toEqual([1, 2]);
    expect(restored?.attempt.progress.stages).toHaveLength(2);
    expect(h.rows()).toHaveLength(0);
  });
  it("checks replay count and duplicate run IDs before any replay request", async () => {
    for (const kind of ["count", "duplicate"]) {
      const data = remote(progress(2)),
        h = harness(null);
      data.summary.stages =
        kind === "count"
          ? Array(7).fill(data.summary.stages[0])
          : ([data.summary.stages[0], data.summary.stages[0]] as typeof data.summary.stages);
      vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
      await expect(h.service.hydrate(scope)).rejects.toThrow("challenge.invalidProgress");
      expect(h.transport.replay).not.toHaveBeenCalled();
      expect(h.store.save).not.toHaveBeenCalled();
    }
  });
  it("does not commit a restore after the owner or active attempt changes during validation", async () => {
    for (const kind of ["owner", "attempt", "hold"]) {
      const data = remote(progress()),
        h = harness(null);
      vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
      vi.mocked(h.transport.replay).mockResolvedValue(data.rows[0] as ApiTypes["ChallengeReplay"]);
      h.verify.mockImplementation(async () => {
        if (kind === "owner") h.owner("owner-b");
        else if (kind === "hold") h.hold();
        else h.replace(view(progress()));
      });
      await expect(h.service.hydrate(scope)).rejects.toBeInstanceOf(AccountError);
      expect(h.store.save).not.toHaveBeenCalled();
    }
  });
  it("keeps the exact local pending final when the server has its six stages", async () => {
    const value = progress(6, "pending"),
      data = remote(value),
      h = harness(value);
    vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
    vi.mocked(h.transport.replay).mockImplementation(
      async (id) => data.rows.find((row) => row.runId === id) as ApiTypes["ChallengeReplay"],
    );
    expect((await h.service.hydrate(scope))?.attempt.progress).toEqual(value);
    expect(h.transport.replay).toHaveBeenCalledTimes(6);
    expect(h.transport.submit).not.toHaveBeenCalled();
  });
  it("restores a canonical suffix while preserving the sparse local prefix", async () => {
    const value = progress(2),
      h = harness(value),
      data = remote({
        ...progress(3),
        attemptId: value.attemptId,
      });
    for (const row of data.rows)
      row.board = canonicalizeBoard(row.board as BoardSnapshot, scope.defaults);
    vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
    vi.mocked(h.transport.replay).mockImplementation(
      async (id) => data.rows.find((row) => row.runId === id) as ApiTypes["ChallengeReplay"],
    );
    const saved = await h.service.hydrate(scope);
    expect(saved?.attempt.progress.stages.slice(0, 2)).toEqual(value.stages);
    expect(saved?.attempt.progress.stages[2]?.board).toEqual(data.rows[2]?.board);
    expect(h.verify).toHaveBeenCalledTimes(2);
    expect(h.verify.mock.calls[0]?.[0].stages[0]?.board).toEqual(data.rows[0]?.board);
    expect(h.verify.mock.calls[1]?.[0].stages[0]?.board).toEqual(value.stages[0]?.board);
  });
  it("keeps the sparse pending final across canonical restore and adds one official result", async () => {
    const value = progress(6, "pending"),
      h = harness(value),
      data = remote(value);
    for (const row of data.rows)
      row.board = canonicalizeBoard(row.board as BoardSnapshot, scope.defaults);
    vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
    vi.mocked(h.transport.replay).mockImplementation(
      async (id) => data.rows.find((row) => row.runId === id) as ApiTypes["ChallengeReplay"],
    );
    expect((await h.service.hydrate(scope))?.attempt.progress).toEqual(value);
    const finished = { ...progress(6, "passed"), attemptId: value.attemptId };
    const complete = remote(finished);
    for (const row of complete.rows)
      row.board = canonicalizeBoard(row.board as BoardSnapshot, scope.defaults);
    vi.mocked(h.transport.progress).mockResolvedValue(complete.summary);
    vi.mocked(h.transport.replay).mockImplementation(
      async (id) => complete.rows.find((row) => row.runId === id) as ApiTypes["ChallengeReplay"],
    );
    expect((await h.service.hydrate(scope))?.attempt.progress).toEqual(finished);
    expect(h.transport.submit).not.toHaveBeenCalled();
  });
  it("passes the unmodified remote board to native policy validation before any merge", async () => {
    const value = progress(),
      h = harness(value),
      data = remote(value);
    const row = data.rows[0];
    if (!row) throw new Error("missing replay");
    row.board = canonicalizeBoard(row.board as BoardSnapshot, scope.defaults);
    const worker = (row.board as BoardSnapshot).parts.find((part) => part.type === "svc.worker");
    if (!worker) throw new Error("missing worker");
    worker.props.cpuMs = 5;
    vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
    vi.mocked(h.transport.replay).mockResolvedValue(row);
    h.verify.mockImplementation(async (candidate) => {
      expect(candidate.stages[0]?.board).toEqual(row.board);
      throw new AccountError("invalid");
    });
    await expect(h.service.hydrate(scope)).rejects.toMatchObject({ code: "invalid" });
    expect(h.verify).toHaveBeenCalledOnce();
    expect(h.store.save).not.toHaveBeenCalled();
  });
  it("keeps a fully synced final historical across later offline reads", async () => {
    const value = progress(6, "passed"),
      h = harness(value);
    expect(await h.service.flush(scope)).toBe("synced");
    const data = remote(value);
    data.summary.current = false;
    vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
    await expect(h.service.hydrate(scope)).rejects.toMatchObject({ code: "history" });
    expect(h.current()?.attempt.historical).toBe(true);
    expect(h.current()?.attempt.receipts).toHaveLength(7);
    expect(h.rows()).toHaveLength(0);
    vi.mocked(h.transport.owner).mockRejectedValue(new TypeError("offline"));
    await expect(h.service.read(scope)).rejects.toMatchObject({ code: "history" });
    const old = h.current()?.attempt.progress;
    expect(old).toEqual(value);
  });
  it("persists history if source changes between the progress summary and private replays", async () => {
    const value = progress(2),
      h = harness(value),
      data = remote(value);
    if (data.rows[0]) data.rows[0].current = false;
    vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
    vi.mocked(h.transport.replay).mockImplementation(
      async (id) => data.rows.find((row) => row.runId === id) as ApiTypes["ChallengeReplay"],
    );
    await expect(h.service.hydrate(scope)).rejects.toMatchObject({ code: "history" });
    expect(h.current()?.attempt.historical).toBe(true);
    expect(h.current()?.attempt.progress).toEqual(value);
    expect(h.store.save).not.toHaveBeenCalled();
  });
  it("checks the full replay set before marking a historical restore", async () => {
    for (const kind of ["shape", "identity"]) {
      const value = progress(2),
        h = harness(value),
        data = remote(value);
      if (data.rows[0]) data.rows[0].current = false;
      const changed = data.rows[1];
      if (!changed) throw new Error("missing second replay");
      if (kind === "shape") changed.report = null as unknown as typeof changed.report;
      else changed.inputHash = "b".repeat(64);
      vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
      vi.mocked(h.transport.replay).mockImplementation(
        async (id) => data.rows.find((row) => row.runId === id) as ApiTypes["ChallengeReplay"],
      );
      await expect(h.service.hydrate(scope)).rejects.toMatchObject({ code: "invalid" });
      expect(h.store.markHistorical).not.toHaveBeenCalled();
      expect(h.current()?.attempt.historical).toBe(false);
    }
  });
  it("starts a new attempt after history without clearing the old marker", async () => {
    const value = progress(),
      h = harness(value),
      old = h.current();
    if (!old) throw new Error("missing attempt");
    old.attempt.historical = true;
    const fresh = await h.service.start(scope);
    expect(fresh.active.attemptId).not.toBe(old.active.attemptId);
    expect(fresh.attempt.historical).toBe(false);
    expect(fresh.attempt.receipts).toHaveLength(0);
    expect(old.attempt.historical).toBe(true);
  });
  it("rejects malformed server summaries instead of using cached progress", async () => {
    for (const malformed of [
      null,
      {},
      { runId: 4 },
      { runId: "run-1", inputHash: "bad", stars: 3, hintTier: 0, stageId: "s1" },
    ]) {
      const value = progress(),
        h = harness(value),
        data = remote(value);
      data.summary.stages = [malformed] as ApiTypes["ChallengeProgress"]["stages"];
      vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
      await expect(h.service.hydrate(scope)).rejects.toMatchObject({ code: "invalid" });
      expect(h.store.markHistorical).not.toHaveBeenCalled();
      expect(h.transport.replay).not.toHaveBeenCalled();
    }
  });
  it("does not mark another attempt from an unrelated historical response", async () => {
    const h = harness(),
      data = remote(progress());
    data.summary.current = false;
    vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
    await expect(h.service.hydrate(scope)).rejects.toMatchObject({ code: "invalid" });
    expect(h.store.markHistorical).not.toHaveBeenCalled();
  });
  it("does not commit a remote candidate after history is learned during native checks", async () => {
    const value = progress(),
      h = harness(value),
      data = remote(value);
    vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
    vi.mocked(h.transport.replay).mockResolvedValue(data.rows[0] as ApiTypes["ChallengeReplay"]);
    h.verify.mockImplementation(async () => {
      const current = h.current();
      if (current) current.attempt.historical = true;
    });
    await expect(h.service.hydrate(scope)).rejects.toMatchObject({ code: "history" });
    expect(h.store.save).not.toHaveBeenCalled();
  });
  it("rejects a forged native restore and historical server content without storing it", async () => {
    for (const kind of ["native", "history"]) {
      const data = remote(progress()),
        h = harness(null);
      if (kind === "history") data.summary.current = false;
      vi.mocked(h.transport.progress).mockResolvedValue(data.summary);
      vi.mocked(h.transport.replay).mockResolvedValue(data.rows[0] as ApiTypes["ChallengeReplay"]);
      h.verify.mockRejectedValue(new AccountError("invalid"));
      await expect(h.service.hydrate(scope)).rejects.toBeInstanceOf(AccountError);
      expect(h.store.save).not.toHaveBeenCalled();
    }
  });
});

describe("immutable submission evidence", () => {
  it("compares sparse and dense boards with trusted catalog defaults", () => {
    const envelope = makeEnvelopes(scope, progress(), 100)[0] as Envelope;
    const sparse = replay(envelope),
      dense = structuredClone(sparse);
    dense.board = canonicalizeBoard(sparse.board as BoardSnapshot, scope.defaults);
    expect(dense.board).not.toEqual(sparse.board);
    expect(checkReplay(scope, dense, envelope, dense.runId).inputHash).toBe(envelope.inputHash);
    expect(
      checkReplay(
        scope,
        sparse,
        { ...envelope, body: { ...envelope.body, board: dense.board } },
        sparse.runId,
      ).inputHash,
    ).toBe(envelope.inputHash);
    expect(() => checkReplay({ ...scope, defaults: {} }, dense, envelope, dense.runId)).toThrow();
  });
  it("rejects changed settings, positions and links in a canonical replay or restored prefix", () => {
    const value = progress(),
      envelope = makeEnvelopes(scope, value, 100)[0] as Envelope;
    const exact = replay(envelope);
    const changes = [
      (copy: typeof board) => {
        const part = copy.parts.find((part) => part.type === "queue.work");
        if (part) part.props.maxAttempts = 8;
      },
      (copy: typeof board) => {
        const part = copy.parts.find((part) => part.type === "svc.worker");
        if (part) part.props.cpuMs = 5;
      },
      (copy: typeof board) => {
        if (copy.parts[0]) copy.parts[0].x += 1;
      },
      (copy: typeof board) => {
        if (copy.connections[0]) copy.connections[0].timeoutMs += 1;
      },
      (copy: typeof board) => {
        if (copy.connections[0]) copy.connections[0].to.port = "different";
      },
    ];
    for (const change of changes) {
      const changed = canonicalizeBoard(exact.board as BoardSnapshot, scope.defaults);
      change(changed);
      expect(() =>
        checkReplay(scope, { ...exact, board: changed }, envelope, exact.runId),
      ).toThrow();
      const restored = structuredClone(value);
      if (restored.stages[0]) restored.stages[0].board = changed;
      expect(() => mergeProgress(scope, value, restored)).toThrow("challenge.changed");
    }
  });
  it("fixes source, mode, seeds and final hint level without caller lab fields", () => {
    const value = progress(6, "passed"),
      rows = makeEnvelopes(scope, value, 100);
    expect(rows).toHaveLength(7);
    for (const row of rows) {
      expect(row.body.mode).toBe("challenge");
      expect(row.body.lab).toBeNull();
      expect(row.body.answer).toBeNull();
      expect(row.body.editLog).toBeNull();
      expect(row.body.checkpoints).toEqual([]);
    }
    expect(rows[6]?.body.seed).toBe(challenge.spec.burnIn.seed);
    expect(rows[6]?.body.hintTier).toBe(0);
    expect(rows[6]?.body.board).toEqual(value.stages[5]?.board);
  });
  it("rejects rewritten completed prefixes and changes after a final", () => {
    const value = progress(2),
      changed = structuredClone(value);
    changed.revision++;
    if (changed.stages[0]) changed.stages[0].hintTier = 1;
    expect(() => checkTransition(value, changed)).toThrow("challenge.changed");
    const done = progress(6, "passed");
    expect(() => checkTransition(done, { ...done, revision: done.revision + 1 })).toThrow();
  });
  it("rejects a wrong seed, hint, board, report, run, version or input hash", () => {
    const envelope = makeEnvelopes(scope, progress(), 100)[0] as Envelope,
      exact = replay(envelope);
    for (const change of [
      { seed: "999999999" },
      { hintTier: 2 },
      { board: { ...exact.board, parts: [] } },
      { report: { ...exact.report, ticksCompleted: 2 } },
      { runId: "other" },
      { contentVersion: "old" },
      { inputHash: "b".repeat(64) },
      { current: false },
      { verified: false },
    ])
      expect(() => checkReplay(scope, { ...exact, ...change }, envelope, exact.runId)).toThrow();
  });
  it("rejects conflicting stage prefixes and a replaced final board", () => {
    const value = progress(6, "pending"),
      data = remote(value),
      restored = fromReplays(scope, data.summary, data.rows).progress;
    if (restored.stages[0]) restored.stages[0].hintTier = 1;
    expect(() => mergeProgress(scope, value, restored)).toThrow();
    const finalData = remote(progress(6, "passed"));
    if (finalData.rows[6]) finalData.rows[6].board = { ...board, parts: [] };
    expect(() => fromReplays(scope, finalData.summary, finalData.rows)).toThrow();
  });
});
