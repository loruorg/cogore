import { beforeEach, describe, expect, it, vi } from "vitest";

const get = vi.fn();
vi.mock("../../lib/api", () => ({ api: { GET: get } }));

async function load() {
  vi.resetModules();
  return (await import("./methods")).signInMethods;
}
const answer = (status: number, data?: unknown) => ({
  data,
  response: new Response(null, { status }),
});

beforeEach(() => get.mockReset());

describe("Optional sign-in methods", () => {
  it("shows GitHub only when the API says it is on, and asks once per page", async () => {
    get.mockResolvedValue(answer(200, { github: true }));
    const signInMethods = await load();
    expect(await signInMethods()).toEqual({ github: true });
    expect(await signInMethods()).toEqual({ github: true });
    expect(get).toHaveBeenCalledTimes(1);
    expect(get).toHaveBeenCalledWith("/v1/auth/methods");
  });
  it("keeps GitHub off when the API has it off or the value is not true", async () => {
    for (const github of [false, "yes", 1, null]) {
      get.mockResolvedValue(answer(200, { github }));
      expect(await (await load())()).toEqual({ github: false });
    }
  });
  it("keeps GitHub off when the answer fails, and asks again later", async () => {
    get.mockRejectedValueOnce(new TypeError("Failed to fetch"));
    get.mockResolvedValueOnce(answer(503));
    get.mockResolvedValueOnce(answer(200, { github: true }));
    const signInMethods = await load();
    expect(await signInMethods()).toEqual({ github: false });
    expect(await signInMethods()).toEqual({ github: false });
    expect(await signInMethods()).toEqual({ github: true });
    expect(await signInMethods()).toEqual({ github: true });
    expect(get).toHaveBeenCalledTimes(3);
  });
});
