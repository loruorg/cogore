import { describe, expect, it } from "vitest";
import {
  type ChatMessage,
  followCamera,
  inviteFrom,
  mergeChat,
  readPresence,
  roomIdFrom,
  viewOf,
} from "./data";

describe("room links", () => {
  it("reads the room id and the invite code", () => {
    expect(roomIdFrom("/room/AbC_12-x")).toBe("AbC_12-x");
    expect(roomIdFrom("/room/AbC/")).toBe("AbC");
    expect(roomIdFrom("/room")).toBeNull();
    expect(roomIdFrom("/room/a.b")).toBeNull();
    expect(roomIdFrom("/room/a/b")).toBeNull();
    const code = "a".repeat(43);
    expect(inviteFrom(`#invite=${code}`)).toBe(code);
    expect(inviteFrom("#invite=short")).toBeNull();
    expect(inviteFrom("")).toBeNull();
  });
});

describe("presence", () => {
  const members = new Set(["u1", "u2"]);
  it("keeps only checked numbers from current members", () => {
    expect(
      readPresence(
        { v: 1, user: "u1", pointer: { x: 4, y: 5 }, view: { cx: 1, cy: 2, w: 300, h: 200 } },
        members,
      ),
    ).toEqual({
      v: 1,
      user: "u1",
      pointer: { x: 4, y: 5 },
      view: { cx: 1, cy: 2, w: 300, h: 200 },
    });
    expect(readPresence({ v: 1, user: "stranger", pointer: null, view: null }, members)).toBeNull();
    expect(readPresence({ v: 2, user: "u1" }, members)).toBeNull();
    expect(
      readPresence(
        { v: 1, user: "u2", pointer: { x: "1", y: 2 }, view: { cx: 0, cy: 0, w: 0, h: 1 } },
        members,
      ),
    ).toEqual({ v: 1, user: "u2", pointer: null, view: null });
  });
  it("follows the leader's view on a host of another size", () => {
    const leader = { x: 100, y: 50, zoom: 2 };
    const view = viewOf(leader, 1000, 600);
    expect(view).toEqual({ cx: 200, cy: 125, w: 500, h: 300 });
    const camera = followCamera(view, 500, 600);
    expect(camera.zoom).toBe(1);
    expect(viewOf(camera, 500, 600).cx).toBe(200);
    expect(viewOf(camera, 500, 600).cy).toBe(125);
    expect(followCamera(view, 1000, 600)).toEqual(leader);
  });
});

describe("chat", () => {
  const message = (id: string, createdAt: string, status: ChatMessage["status"] = "ok") => ({
    id,
    roomId: "r",
    userId: "u1",
    text: id,
    status,
    createdAt,
  });
  it("orders by time and keeps one copy of each message", () => {
    const merged = mergeChat(
      [message("b", "2026-10-12T10:01:00Z"), message("a", "2026-10-12T10:00:00Z")],
      [message("b", "2026-10-12T10:01:00Z", "hidden"), message("c", "2026-10-12T10:02:00Z")],
    );
    expect(merged.map((item) => `${item.id}:${item.status}`)).toEqual(["a:ok", "b:hidden", "c:ok"]);
  });
});
