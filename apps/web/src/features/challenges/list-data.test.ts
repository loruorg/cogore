import { afterEach, describe, expect, it, vi } from "vitest";
import {
  type ChallengeData,
  challengeDataPath,
  fetchChallengeData,
  withChallengeData,
} from "./list-data";

const loaded = {
  challenge: { spec: { id: "a" } },
  prices: { "2026-10": { version: "2026-10" } },
  defaults: {},
  catalog: [],
} as unknown as ChallengeData;

describe("challenge data on first use", () => {
  it("loads nothing when the read does not use the data", async () => {
    const load = vi.fn(async () => loaded);
    const read = vi.fn(async (data: ChallengeData) => (data ? "none" : "never"));
    expect(await withChallengeData(load, read, () => false)).toBe("none");
    expect(load).not.toHaveBeenCalled();
    expect(read).toHaveBeenCalledOnce();
  });

  it("reads again with the loaded data after any use of a stand-in", async () => {
    const uses: ((data: ChallengeData) => unknown)[] = [
      (data) => data.challenge.spec.id,
      (data) => data.prices["2026-10"],
      (data) => Object.keys(data.defaults),
      (data) => data.catalog.filter(Boolean),
      (data) => "spec" in data.challenge,
      (data) => ({ ...data.prices }),
      (data) => JSON.stringify(data.challenge),
      (data) => Object.getPrototypeOf(data.catalog),
    ];
    for (const use of uses) {
      const load = vi.fn(async () => loaded);
      const read = vi.fn(async (data: ChallengeData) => {
        use(data);
        return data.challenge.spec.id;
      });
      expect(await withChallengeData(load, read, () => false)).toBe("a");
      expect(load).toHaveBeenCalledOnce();
      expect(read).toHaveBeenCalledTimes(2);
      expect(read.mock.calls[1]?.[0]).toBe(loaded);
    }
  });

  it("reads again with the loaded data when a read finds progress without the data", async () => {
    const load = vi.fn(async () => loaded);
    const read = vi.fn(async (data: ChallengeData) => ({ progress: 1, loaded: data === loaded }));
    expect(await withChallengeData(load, read, (row) => row.progress > 0)).toEqual({
      progress: 1,
      loaded: true,
    });
    expect(load).toHaveBeenCalledOnce();
  });

  it("keeps an error that comes before any use of the data", async () => {
    const load = vi.fn(async () => loaded);
    const error = new Error("challenge.changed");
    await expect(
      withChallengeData(
        load,
        async () => {
          throw error;
        },
        () => false,
      ),
    ).rejects.toBe(error);
    expect(load).not.toHaveBeenCalled();
  });

  it("discards an error that a use of the data caused, also after a wrapper changed it", async () => {
    const load = vi.fn(async () => loaded);
    const read = vi.fn(async (data: ChallengeData) => {
      try {
        return data.challenge.spec.id;
      } catch {
        throw new Error("challenge.invalidProgress");
      }
    });
    expect(await withChallengeData(load, read, () => false)).toBe("a");
    expect(load).toHaveBeenCalledOnce();
  });

  it("gives a load failure to the caller", async () => {
    const read = async (data: ChallengeData) => data.challenge.spec.id;
    await expect(
      withChallengeData(
        async () => {
          throw new Error("challenge.unavailable");
        },
        read,
        () => false,
      ),
    ).rejects.toThrow("challenge.unavailable");
  });
});

describe("challenge data files", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("has a versioned, hashed name in the content folder", () => {
    expect(challengeDataPath("dev-1", "0123456789abcdef", "url-shortener")).toBe(
      "/packs/dev-1/challenge-url-shortener.0123456789abcdef.json",
    );
  });

  it("accepts only a complete file of the asked challenge", async () => {
    const reply = (status: number, body: unknown) =>
      vi.fn(async () => new Response(JSON.stringify(body), { status }));
    vi.stubGlobal("fetch", reply(200, loaded));
    expect(await fetchChallengeData("/a.json", "a")).toEqual(loaded);
    for (const [status, body, id] of [
      [404, loaded, "a"],
      [200, loaded, "b"],
      [200, { ...loaded, catalog: null }, "a"],
      [200, { ...loaded, prices: null }, "a"],
      [200, { ...loaded, defaults: undefined }, "a"],
      [200, null, "a"],
    ] as const) {
      vi.stubGlobal("fetch", reply(status, body));
      await expect(fetchChallengeData("/a.json", id)).rejects.toThrow("challenge.unavailable");
    }
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => {
        throw new TypeError("Failed to fetch");
      }),
    );
    await expect(fetchChallengeData("/a.json", "a")).rejects.toThrow("challenge.unavailable");
  });
});
