import { render } from "@cogore/study/exchange";
import { afterEach, expect, it, vi } from "vitest";
import { send } from "./connect";

const note = {
  key: "lesson:one/a",
  front: "What is $2^3$?",
  back: "8",
  tags: ["math"],
  deck: ["Topic", "Unit"],
};

function session(...replies: unknown[]) {
  const requests: string[] = [];
  vi.stubGlobal("fetch", (url: string, init: RequestInit) => {
    expect(url).toBe("http://127.0.0.1:8765");
    expect(init).toMatchObject({
      credentials: "omit",
      redirect: "error",
      referrerPolicy: "no-referrer",
    });
    requests.push(String(init.body));
    return Promise.resolve(Response.json({ result: replies.shift(), error: null }));
  });
  return requests;
}
const ok = (result: unknown) => ({ result, error: null });
const allowed = { permission: "granted", requireApiKey: false };

afterEach(() => {
  vi.unstubAllGlobals();
});

it("sends no card data without permission", async () => {
  const requests = session({ permission: "denied" });
  await expect(send([note])).rejects.toThrow("denied");
  expect(requests).toHaveLength(1);
  expect(JSON.parse(requests[0] ?? "")).toEqual({
    action: "requestPermission",
    version: 6,
    params: {},
  });
  const locked = session({ ...allowed, requireApiKey: true });
  await expect(send([note])).rejects.toThrow("locked");
  expect(locked).toEqual(requests);
});

it("updates the same marked note even when its front changes", async () => {
  const requests = session(
    allowed,
    [],
    null,
    [ok([])],
    [ok(1)],
    [ok(123)],
    allowed,
    ["Cogore"],
    [ok([123])],
    [ok(null), ok(null)],
  );
  await send([note]);
  await send([{ ...note, front: "Edited" }]);
  const { marker } = await render(note);
  expect(requests[3]).toBe(requests[8]);
  expect(requests[3]).toContain(`note:Cogore tag:${marker}`);
  expect(requests[5]).toContain(marker);
  expect(requests.filter((body) => body.includes('"addNote"'))).toHaveLength(1);
  expect(JSON.parse(requests[9] ?? "").params.actions[0]).toMatchObject({
    action: "updateNoteFields",
    params: { note: { id: 123, fields: { Front: "Edited" } } },
  });
});

it("does not add another note after an ambiguous match or an API error", async () => {
  for (const response of [ok([1, 2]), { error: "Unknown field", result: null }]) {
    const requests = session(allowed, ["Cogore"], [response]);
    await expect(send([note])).rejects.toThrow("connection");
    expect(requests).toHaveLength(3);
  }
});
