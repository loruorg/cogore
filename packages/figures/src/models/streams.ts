/**
 * Transport: a page loads 30 small files over a link with a 90 ms round trip. HTTP/1.1 opens 6
 * connections (TCP and TLS: 2 round trips each, in parallel), then each connection carries one
 * request at a time: 2 + 30 / 6 = 7 round trips. HTTP/2 sends all 30 as streams on one
 * connection: 2 + 1 = 3. HTTP/3 (QUIC) opens in 1 round trip: 1 + 1 = 2.
 */
export const STREAMS = {
  protocols: [
    { name: "HTTP/1.1", connections: 6, handshake: 2, headerBytes: 700 },
    { name: "HTTP/2", connections: 1, handshake: 2, headerBytes: 60 },
    { name: "HTTP/3", connections: 1, handshake: 1, headerBytes: 60 },
  ] as const,
  start: 0,
  files: 30,
  rttMs: 90,
  lanes: 6,
} as const;

export function streams(index: number) {
  const i = Math.max(0, Math.min(STREAMS.protocols.length - 1, index));
  const p = STREAMS.protocols[i] ?? STREAMS.protocols[0];
  const rounds = Math.ceil(STREAMS.files / (p.connections === 1 ? STREAMS.files : p.connections));
  const trips = p.handshake + rounds;
  return {
    name: p.name,
    connections: p.connections,
    handshake: p.handshake,
    rounds,
    trips,
    ms: trips * STREAMS.rttMs,
    headerBytes: p.headerBytes,
  };
}

/** World layout: the browser, a duct of six connection lanes, the server. */
export const STREAMS_LAYOUT = {
  board: { w: 222, d: 104 },
  browser: { x: 12, y: 22, w: 46, d: 58 },
  server: { x: 160, y: 26, w: 42, d: 50 },
  duct: { x0: 62, x1: 156 },
} as const;

/** Plan y of connection lane k. */
export function laneAt(k: number): number {
  return 30 + k * 8.4;
}

/** The lane that HTTP/2 and HTTP/3 use. */
export const ONE_LANE = 2;

/** Plan rectangle of file cell i on the browser (6 x 5). */
export function fileCell(i: number) {
  const { browser } = STREAMS_LAYOUT;
  return {
    x: browser.x + 6 + (i % 6) * 5.8,
    y: browser.y + 10 + Math.floor(i / 6) * 8.4,
    w: 4.6,
    d: 7,
  };
}
