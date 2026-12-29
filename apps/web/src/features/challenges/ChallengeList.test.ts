import type { PartSpec, World } from "@cogore/schema";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { hydrateChallengeAccount, readAccountProgress } from "./account";
import { progress, scope, view } from "./account/fixtures.test-support";
import { TransportError } from "./account/transport";
import { AccountError } from "./account/types";
import {
  filterChallenges,
  readChallengeListProgress,
  refreshAccountListProgress,
} from "./ChallengeList";
import type { ChallengeData } from "./list-data";
import { readProgress } from "./progress";
import { recheckProgress } from "./restore";

vi.mock("./progress", async (load) => ({
  ...(await load<typeof import("./progress")>()),
  readProgress: vi.fn(),
}));
vi.mock("./restore", () => ({ recheckProgress: vi.fn() }));

vi.mock("./account", () => ({
  hydrateChallengeAccount: vi.fn(),
  readAccountProgress: vi.fn(),
}));

function row(id: string, focus: string, worlds: World[], difficulty: number) {
  return { id, focus, worlds, difficulty };
}

const rows = [
  row("queue", "Reliability", ["queue"], 3),
  row("mixed", "Reliability", ["store", "queue"], 4),
  row("cache", "Capacity", ["cache"], 2),
];
const all = { world: "", focus: "", difficulty: "" };

describe("challenge list filtering", () => {
  it("keeps every row in its source order when all filters are clear", () => {
    const result = filterChallenges(rows, all);
    expect(result).toEqual(rows);
    expect(result[0]).toBe(rows[0]);
  });

  it("includes a challenge when any of its stages uses the selected world", () => {
    expect(filterChallenges(rows, { ...all, world: "queue" })).toEqual(rows.slice(0, 2));
    expect(filterChallenges(rows, { ...all, world: "store" })).toEqual([rows[1]]);
  });

  it("matches the highest stage difficulty of a row", () => {
    expect(filterChallenges(rows, { ...all, difficulty: "2" })).toEqual([rows[2]]);
    expect(filterChallenges(rows, { ...all, difficulty: "1" })).toEqual([]);
  });

  it("applies world, focus, and difficulty together without changing source rows", () => {
    const before = JSON.stringify(rows);
    expect(
      filterChallenges(rows, { world: "queue", focus: "Reliability", difficulty: "4" }),
    ).toEqual([rows[1]]);
    expect(JSON.stringify(rows)).toBe(before);
  });

  it("returns an empty result for conflicting filters, an unknown world, or no rows", () => {
    expect(filterChallenges(rows, { ...all, world: "cache", focus: "Reliability" })).toEqual([]);
    expect(filterChallenges(rows, { ...all, world: "missing" })).toEqual([]);
    expect(filterChallenges([], all)).toEqual([]);
  });
});

describe("challenge list account authority", () => {
  beforeEach(() => {
    vi.mocked(hydrateChallengeAccount).mockReset();
  });

  it("checks the server even when checked local progress exists", async () => {
    const local = view(progress());
    const remote = view(progress(2));
    vi.mocked(hydrateChallengeAccount).mockResolvedValue(remote);
    expect(await refreshAccountListProgress(scope, local)).toBe(remote);
    expect(hydrateChallengeAccount).toHaveBeenCalledExactlyOnceWith(scope);
  });

  it("rejects cached fallback after history, identity, invalid data or session errors", async () => {
    const local = view(progress());
    for (const error of [
      new AccountError("history"),
      new AccountError("changed"),
      new AccountError("invalid"),
      new AccountError("held"),
      new TransportError(401, "auth.required"),
      new TransportError(403, "auth.forbidden"),
      new Error("challenge.invalidProgress"),
    ]) {
      vi.mocked(hydrateChallengeAccount).mockRejectedValue(error);
      await expect(refreshAccountListProgress(scope, local)).rejects.toBe(error);
    }
  });

  it("keeps checked local progress through temporary network and native availability failures", async () => {
    const local = view(progress());
    for (const error of [
      new TypeError("Failed to fetch"),
      new DOMException("Timed out", "TimeoutError"),
      new DOMException("Aborted", "AbortError"),
      new TransportError(408, "request.timeout"),
      new TransportError(429, "request.limited"),
      new TransportError(503, "request.unavailable"),
      new AccountError("unavailable"),
    ]) {
      vi.mocked(hydrateChallengeAccount).mockRejectedValue(error);
      expect(await refreshAccountListProgress(scope, local)).toBe(local);
    }
  });

  it("does not turn a failed first read into a checked empty account", async () => {
    const error = new TypeError("Failed to fetch");
    vi.mocked(hydrateChallengeAccount).mockRejectedValue(error);
    await expect(refreshAccountListProgress(scope, null)).rejects.toBe(error);
  });

  it("keeps a checked local attempt when the server has no accepted result yet", async () => {
    const local = view(progress());
    vi.mocked(hydrateChallengeAccount).mockResolvedValue(null);
    expect(await refreshAccountListProgress(scope, local)).toBe(local);
    expect(await refreshAccountListProgress(scope, null)).toBeNull();
  });
});

/** The data a list row loads only when a saved attempt needs a recheck. */
const data = (): ChallengeData => ({
  challenge: scope.challenge,
  prices: scope.prices,
  defaults: scope.defaults,
  catalog: [] as PartSpec[],
});
/** Like the real readers, a mock uses the challenge only when it has a saved attempt. */
const guestRead = (saved: Awaited<ReturnType<typeof readProgress>>) =>
  vi.mocked(readProgress).mockImplementation(async (_identity, challenge) => {
    if (saved.progress) expect(challenge.spec.id).toBe(scope.identity.challengeId);
    return saved;
  });
const guest = { ownerId: null, identity: scope.identity };
const account = { ownerId: scope.ownerId, identity: scope.identity };

describe("list restore catalog and authority", () => {
  beforeEach(() => vi.clearAllMocks());
  it("loads no challenge data for a guest with no saved attempt", async () => {
    guestRead({ progress: null, older: true });
    const load = vi.fn(async () => data());
    expect(await readChallengeListProgress({ ...guest, load })).toEqual({
      state: "checked",
      progress: null,
      older: true,
    });
    expect(load).not.toHaveBeenCalled();
    expect(recheckProgress).not.toHaveBeenCalled();
  });
  it("does not publish a guest row until recheck receives the exact loaded data", async () => {
    const loaded = data(),
      saved = { progress: progress(), older: false };
    guestRead(saved);
    let release = () => {};
    const wait = new Promise<void>((resolve) => {
      release = resolve;
    });
    vi.mocked(recheckProgress).mockImplementation(async (...args) => {
      expect(args[1]).toBe(loaded.challenge);
      expect(args[2]).toBe(loaded.prices);
      expect(args[4]).toBe(loaded.catalog);
      await wait;
    });
    const load = vi.fn(async () => loaded);
    let published = false;
    const result = readChallengeListProgress({ ...guest, load }).then((row) => {
      published = true;
      return row;
    });
    await vi.waitFor(() => expect(recheckProgress).toHaveBeenCalledOnce());
    expect(load).toHaveBeenCalledOnce();
    expect(vi.mocked(readProgress).mock.calls.at(-1)?.[1]).toBe(loaded.challenge);
    expect(published).toBe(false);
    release();
    expect(await result).toEqual({ state: "checked", ...saved });
    vi.mocked(recheckProgress).mockRejectedValue(new Error("challenge.unavailable"));
    await expect(readChallengeListProgress({ ...guest, load })).rejects.toThrow("unavailable");
  });
  it("shows no saved stage when the challenge data does not load", async () => {
    guestRead({ progress: progress(), older: false });
    const load = vi.fn(async () => {
      throw new Error("challenge.unavailable");
    });
    await expect(readChallengeListProgress({ ...guest, load })).rejects.toThrow("unavailable");
    expect(recheckProgress).not.toHaveBeenCalled();
  });
  it("loads no challenge data for an account with no local or server attempt", async () => {
    vi.mocked(readAccountProgress).mockResolvedValue(null);
    vi.mocked(hydrateChallengeAccount).mockResolvedValue(null);
    const load = vi.fn(async () => data());
    expect(await readChallengeListProgress({ ...account, load })).toEqual({
      state: "checked",
      progress: null,
      older: false,
    });
    expect(load).not.toHaveBeenCalled();
  });
  it("gives local and server account verification the loaded data and stops stale list reads", async () => {
    const loaded = data(),
      local = view(progress());
    vi.mocked(readAccountProgress).mockResolvedValue(local);
    vi.mocked(hydrateChallengeAccount).mockResolvedValue(local);
    const load = vi.fn(async () => loaded);
    expect(await readChallengeListProgress({ ...account, load })).toMatchObject({
      state: "checked",
      progress: local.attempt.progress,
    });
    expect(load).toHaveBeenCalledOnce();
    const input = { ...account, ...loaded };
    expect(vi.mocked(readAccountProgress).mock.calls.at(-1)?.[0]).toEqual(input);
    expect(vi.mocked(hydrateChallengeAccount).mock.calls.at(-1)?.[0]).toEqual(input);
    expect(vi.mocked(hydrateChallengeAccount).mock.calls.at(-1)?.[0].catalog).toBe(loaded.catalog);
    vi.mocked(hydrateChallengeAccount).mockClear();
    expect(await readChallengeListProgress({ ...account, load }, () => false)).toBeNull();
    expect(hydrateChallengeAccount).not.toHaveBeenCalled();
  });
  it("checks a server attempt again with the loaded data when the first read needs it", async () => {
    const loaded = data(),
      remote = view(progress(2));
    vi.mocked(readAccountProgress).mockResolvedValue(null);
    vi.mocked(hydrateChallengeAccount).mockImplementation(async (input) => {
      // The real service reads the challenge to rebuild the server attempt.
      expect(input.challenge.spec.id).toBe(scope.identity.challengeId);
      return remote;
    });
    const load = vi.fn(async () => loaded);
    expect(await readChallengeListProgress({ ...account, load })).toMatchObject({
      progress: remote.attempt.progress,
    });
    expect(load).toHaveBeenCalledOnce();
    expect(hydrateChallengeAccount).toHaveBeenCalledTimes(2);
    expect(vi.mocked(hydrateChallengeAccount).mock.calls[1]?.[0].challenge).toBe(loaded.challenge);
  });
});
