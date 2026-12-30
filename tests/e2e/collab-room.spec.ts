import AxeBuilder from "@axe-core/playwright";
import { type BrowserContext, expect, test, type WebSocketRoute } from "@playwright/test";
import * as decoding from "../../packages/api-client/node_modules/lib0/decoding.js";
import * as encoding from "../../packages/api-client/node_modules/lib0/encoding.js";
import * as awarenessProtocol from "../../packages/api-client/node_modules/y-protocols/awareness.js";
import * as syncProtocol from "../../packages/api-client/node_modules/y-protocols/sync.js";
import { createDocument } from "../../packages/board/src/doc/document";
import source from "../../packages/content/levels/signal/signal-01.json" with { type: "json" };
import type { BoardSnapshot } from "../../packages/schema/src/index";

// /room/{id} (COL-01) with a mocked API and a small Yjs sync server on a routed socket:
// invite join, the board, member avatars, a remote pointer, follow, and moderated chat.

test.use({ serviceWorkers: "block" });
// The API mocks need every request in the page, so the service worker is blocked. Act
// like a browser with no service worker support: a rejected registration would show the
// "Some features could not start" notice, which covers the member row on phones.
test.beforeEach(async ({ context }) => {
  await context.addInitScript(() => {
    delete (Navigator.prototype as { serviceWorker?: unknown }).serviceWorker;
  });
});
const userId = "00000000-0000-7000-8000-00000000000a";
const mira = "00000000-0000-7000-8000-00000000000b";
const roomId = "room-r1AbCdEf";
const boardId = "room-board-1";
const invite = "i".repeat(43);
const user = {
  id: userId,
  handle: "ana",
  displayName: "Ana",
  email: "ana@example.test",
  emailVerified: true,
  hasPasskeys: false,
  locale: "en",
  mfaEnabled: false,
  publicProfile: false,
  rev: "C",
  role: "player",
  showOnLeaderboards: false,
  xp: 1200,
  createdAt: "2026-03-01T10:00:00Z",
  country: null,
  prefs: {
    theme: "oxblood",
    followOsTheme: true,
    reducedMotion: false,
    vibration: true,
    sound: false,
    boardLabelSizePx: 14,
    routing: "trace",
    keyBindings: {},
    dailyReminder: false,
    webPush: false,
    duelMatchmaking: true,
    timezone: null,
  },
};
const room = {
  id: roomId,
  ownerId: mira,
  boardId,
  title: "Checkout rebuild",
  maxMembers: 4,
  driverId: null,
  createdAt: "2026-10-12T09:00:00Z",
  closedAt: null,
  members: [
    { userId: mira, handle: "mira", role: "owner" },
    { userId, handle: "ana", role: "editor" },
  ],
};
const message = (id: string, from: string, text: string, status = "ok") => ({
  id,
  roomId,
  userId: from,
  text,
  status,
  createdAt: `2026-10-12T09:0${id.slice(-1)}:00Z`,
});

async function mock(context: BrowserContext, signedIn: boolean) {
  const calls: { method: string; path: string; body: unknown }[] = [];
  if (signedIn)
    await context.addInitScript((id) => localStorage.setItem("cogore:signed-in", id), userId);
  await context.route(
    (url) => url.pathname.startsWith("/v1/"),
    (route) => {
      const request = route.request();
      const origin = request.headers().origin ?? "*";
      const cors = {
        "access-control-allow-origin": origin,
        "access-control-allow-credentials": "true",
        "access-control-allow-headers": "content-type,x-cogore-csrf",
        "access-control-allow-methods": "GET,POST,DELETE",
      };
      if (request.method() === "OPTIONS") return route.fulfill({ status: 204, headers: cors });
      const where = new URL(request.url()).pathname;
      calls.push({ method: request.method(), path: where, body: request.postDataJSON() });
      const json = (status: number, body: unknown) =>
        route.fulfill({ status, headers: cors, json: body });
      if (where === "/v1/me")
        return signedIn ? json(200, user) : json(401, { detail: "No session." });
      if (where === `/v1/rooms/${roomId}/join`) return json(200, room);
      if (where === `/v1/rooms/${roomId}`) return json(200, room);
      if (where === `/v1/rooms/${roomId}/chat` && request.method() === "GET")
        return json(200, { items: [message("m1", mira, "Add a cache first?")], nextCursor: null });
      if (where === `/v1/rooms/${roomId}/chat`) {
        const text = (request.postDataJSON() as { text: string }).text;
        return json(201, message("m2", userId, text, text.includes("http") ? "hidden" : "ok"));
      }
      if (where === `/v1/rooms/${roomId}/token`)
        return json(200, {
          token: "test-token",
          docId: boardId,
          role: "editor",
          expiresAt: new Date(Date.now() + 600_000).toISOString(),
          url: `${new URL(request.url()).origin.replace(/^http/, "ws")}/v1/sync/${boardId}`,
        });
      return json(404, { detail: "Not found." });
    },
  );
  return calls;
}

function bytes(write: (encoder: encoding.Encoder) => void) {
  const encoder = encoding.createEncoder();
  write(encoder);
  return Buffer.from(encoding.toUint8Array(encoder));
}

/** A Yjs sync peer for one board, plus helpers to push presence and room events. */
async function syncServer(context: BrowserContext) {
  const doc = createDocument(source.given as unknown as BoardSnapshot, { levelId: "signal-01" });
  const sockets: WebSocketRoute[] = [];
  await context.routeWebSocket(new RegExp(`/v1/sync/${boardId}$`), (ws) => {
    sockets.push(ws);
    ws.onMessage((data) => {
      const input = typeof data === "string" ? Buffer.from(data) : data;
      if (input[0] === 6) {
        const ack = Buffer.alloc(6);
        ack[0] = 7;
        input.copy(ack, 1, 1, 5);
        ws.send(ack);
        return;
      }
      if (input[0] === 5) return;
      const decoder = decoding.createDecoder(new Uint8Array(input));
      while (decoding.hasContent(decoder)) {
        const type = decoding.readVarUint(decoder);
        if (type === 0) {
          const reply = bytes((encoder) => {
            encoding.writeVarUint(encoder, 0);
            syncProtocol.readSyncMessage(decoder, encoder, doc, null);
          });
          if (reply.length > 1) ws.send(reply);
        } else if (type === 1) decoding.readVarUint8Array(decoder);
        else return;
      }
    });
  });
  const peerDoc = createDocument();
  const peer = new awarenessProtocol.Awareness(peerDoc);
  return {
    sockets,
    presence(state: Record<string, unknown>) {
      peer.setLocalState(state);
      const update = bytes((encoder) => {
        encoding.writeVarUint(encoder, 1);
        encoding.writeVarUint8Array(
          encoder,
          awarenessProtocol.encodeAwarenessUpdate(peer, [peerDoc.clientID]),
        );
      });
      for (const ws of sockets) ws.send(update);
    },
    event(value: unknown) {
      for (const ws of sockets)
        ws.send(Buffer.concat([Buffer.from([4]), Buffer.from(JSON.stringify(value))]));
    },
  };
}

test("a guest sees one line and a sign-in action", async ({ page, context }) => {
  await mock(context, false);
  await page.goto(`/room/${roomId}#invite=${invite}`);
  await expect(page.getByText("Rooms need an account.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
  // The invite waits in the address for the sign-in.
  await expect(page).toHaveURL(/#invite=/);
});

for (const colorScheme of ["dark", "light"] as const) {
  test.describe(colorScheme, () => {
    test.use({ colorScheme });
    test("a member joins by invite, sees the board, a pointer, follows and chats", async ({
      page,
      context,
    }) => {
      const calls = await mock(context, true);
      const sync = await syncServer(context);
      await page.goto(`/room/${roomId}#invite=${invite}`);
      await expect(page.getByRole("heading", { level: 1, name: "Checkout rebuild" })).toBeVisible();
      // The invite code leaves the address bar, and the join uses it once.
      await expect(page).not.toHaveURL(/invite=/);
      expect(calls.filter((call) => call.path.endsWith("/join"))).toEqual([
        { method: "POST", path: `/v1/rooms/${roomId}/join`, body: { inviteCode: invite } },
      ]);
      // The synced board opens.
      await expect(page.locator(".room-board .board-surface")).toBeVisible();
      await expect.poll(() => sync.sockets.length).toBeGreaterThan(0);
      // Another member's pointer shows with the handle from the room, not from presence.
      sync.presence({
        v: 1,
        user: mira,
        handle: "spoofed",
        pointer: { x: 120, y: 140 },
        view: { cx: 300, cy: 140, w: 700, h: 400 },
      });
      const cursor = page.locator(".room-cursor");
      await expect(cursor).toHaveCount(1);
      await expect(cursor).toHaveText("mira");
      // Presence from a non-member never shows.
      sync.presence({ v: 1, user: "stranger", pointer: { x: 1, y: 1 }, view: null });
      await expect(cursor).toHaveCount(0);
      sync.presence({
        v: 1,
        user: mira,
        pointer: { x: 120, y: 140 },
        view: { cx: 300, cy: 140, w: 700, h: 400 },
      });
      // Follow, then Esc stops it.
      const follow = page.getByRole("button", { name: "Follow mira" });
      // Reachable and 44 px on phones too.
      const box = await follow.boundingBox();
      expect(box?.width ?? 0).toBeGreaterThanOrEqual(44);
      expect(box?.height ?? 0).toBeGreaterThanOrEqual(44);
      await follow.click();
      await expect(follow).toHaveAttribute("aria-pressed", "true");
      await page.keyboard.press("Escape");
      await expect(follow).toHaveAttribute("aria-pressed", "false");
      // Chat: history, a report action on others' messages, and a held message.
      const wide = (page.viewportSize()?.width ?? 0) >= 900;
      if (!wide) await page.getByRole("button", { name: /^Chat/ }).click();
      const chat = page.getByRole("region", { name: "Chat" });
      await expect(chat).toContainText("Add a cache first?");
      await expect(chat.getByRole("button", { name: "Report message" })).toHaveCount(1);
      await chat.getByRole("textbox", { name: "Message" }).fill("See http://example.test");
      await chat.getByRole("button", { name: "Send" }).click();
      await expect(chat).toContainText("Only you see this. It waits for a review.");
      // A checked message from the room socket.
      sync.event({ type: "chat", data: message("m3", mira, "Looks good.") });
      await expect(chat).toContainText("Looks good.");
      // The new message fades in. Check the timestamp after the text has its final color.
      await chat
        .locator(".room-message")
        .last()
        .evaluate((node) =>
          Promise.all(node.getAnimations().map((animation) => animation.finished)).then(() => true),
        );
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth),
      ).toBeLessThanOrEqual(0);
      if (!wide) await page.keyboard.press("Escape");
      await expect(page.locator("html")).toHaveAttribute(
        "data-theme",
        colorScheme === "dark" ? "oxblood" : "white-mask",
      );
      const analysis = await new AxeBuilder({ page }).analyze();
      expect(
        analysis.violations.filter((issue) => ["serious", "critical"].includes(issue.impact ?? "")),
      ).toEqual([]);
    });
  });
}

test.describe("without JavaScript", () => {
  test.use({ javaScriptEnabled: false });
  test("room shows a plain line and a link", async ({ page }) => {
    await page.goto(`/room/${roomId}`);
    // Text and role queries skip <noscript>, so these use CSS.
    await expect(page.locator("noscript h1")).toBeVisible();
    const line = page.locator(".collab-noscript");
    await expect(line).toContainText("Rooms need the Cogore service");
    await expect(line.locator("a")).toHaveAttribute("href", "/map");
  });
});
