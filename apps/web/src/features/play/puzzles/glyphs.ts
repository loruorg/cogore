/**
 * Monochrome glyphs for answer puzzles. One glyph tells the kind of a step
 * (network, disk, memory, CPU, crypto, write, read, wait), never its value.
 * Paths sit on a 24 px grid and draw with a 1.75 px round stroke.
 */
export const glyphPaths = {
  cpu: "M7 7H17V17H7Z M10 10H14V14H10Z M10 3.5V7 M14 3.5V7 M10 17V20.5 M14 17V20.5 M3.5 10H7 M3.5 14H7 M17 10H20.5 M17 14H20.5",
  memory:
    "M3 7H21V15H3Z M7 10.5H9 M11 10.5H13 M15 10.5H17 M5.5 15V18 M9.5 15V18 M14.5 15V18 M18.5 15V18",
  disk: "M3.5 7H20.5V17H3.5Z M7 12H13 M16.5 12H16.6",
  database:
    "M5 6.5C5 4.8 8.1 3.5 12 3.5S19 4.8 19 6.5 15.9 9.5 12 9.5 5 8.2 5 6.5Z M5 6.5V17.5C5 19.2 8.1 20.5 12 20.5S19 19.2 19 17.5V6.5 M5 12C5 13.7 8.1 15 12 15S19 13.7 19 12",
  cache: "M13.5 3L6 13.5H11.5L10.5 21L18 10.5H12.5Z",
  globe:
    "M12 3A9 9 0 1 0 12 21A9 9 0 1 0 12 3Z M12 3C9.6 5.5 8.5 8.5 8.5 12S9.6 18.5 12 21C14.4 18.5 15.5 15.5 15.5 12S14.4 5.5 12 3Z M3.5 9H20.5 M3.5 15H20.5",
  satellite:
    "M9 12L12 9L15 12L12 15Z M10.5 10.5L7 7 M13.5 13.5L17 17 M3 7L7 3L9.5 5.5L5.5 9.5Z M14.5 18.5L18.5 14.5L21 17L17 21Z",
  wireless:
    "M12 11V21 M8.5 21H15.5 M8.8 6.8A4.5 4.5 0 0 0 8.8 13.2 M15.2 6.8A4.5 4.5 0 0 1 15.2 13.2 M6 4A8.5 8.5 0 0 0 6 16 M18 4A8.5 8.5 0 0 1 18 16 M12 10H12.1",
  fiber: "M2.5 12H5 M19 12H21.5 M5 12C7.3 7.5 9.7 7.5 12 12S16.7 16.5 19 12",
  network: "M4 8.5H18 M15 5.5L18 8.5L15 11.5 M20 15.5H6 M9 12.5L6 15.5L9 18.5",
  dns: "M3.5 12.5V4.5A1 1 0 0 1 4.5 3.5H12.5L20.5 11.5L12.5 19.5Z M8 8H8.1",
  lock: "M6 11H18V20.5H6Z M8.5 11V8A3.5 3.5 0 0 1 15.5 8V11 M12 14.5V17",
  key: "M7.5 15.5A3.5 3.5 0 1 1 7.5 8.5A3.5 3.5 0 0 1 7.5 15.5Z M11 12H21 M17.5 12V15 M20.5 12V14.5",
  vote: "M4 13H20V20.5H4Z M7.5 13V4H16.5V13 M9.5 8.5L11.3 10.3L14.5 7",
  leader: "M4 17.5L3 8L8 12L12 5.5L16 12L21 8L20 17.5Z M4.5 20.5H19.5",
  pulse: "M3 12H7L9.5 6L14 18L16.5 12H21",
  card: "M3 6H21V18H3Z M3 10H21 M6.5 14.5H10.5",
  user: "M12 12A4 4 0 1 0 12 4A4 4 0 0 0 12 12Z M4.5 20.5C4.5 16.8 7.9 15 12 15S19.5 16.8 19.5 20.5",
  check: "M12 3L19 6V11.5C19 16 16 19 12 20.5C8 19 5 16 5 11.5V6Z M9 11.8L11.2 14L15.2 10",
  deploy: "M12 3.5V15 M7.5 8L12 3.5L16.5 8 M5 14V20.5H19V14",
  switch:
    "M4 7H8.5L15.5 17H20 M17.5 14.5L20 17L17.5 19.5 M4 17H8.5L10.5 14 M13.5 10L15.5 7H20 M17.5 4.5L20 7L17.5 9.5",
  remove: "M4.5 7H19.5 M9.5 7V4H14.5V7 M6.5 7L7.5 20.5H16.5L17.5 7 M10.5 11V16.5 M13.5 11V16.5",
  create: "M12 3A9 9 0 1 0 12 21A9 9 0 1 0 12 3Z M12 8V16 M8 12H16",
  recover: "M19.5 12A7.5 7.5 0 1 1 17.3 6.7 M19.5 3.5V7.5H15.5",
  write: "M4 20H8L19 9L15 5L4 16Z M13 7L17 11",
  read: "M6 3.5H14.5L18.5 7.5V20.5H6Z M9 11.5H15.5 M9 15.5H15.5",
  send: "M20.5 3.5L3.5 10.5L10.5 13.5L13.5 20.5Z M10.5 13.5L20.5 3.5",
  receive: "M4 14V20H20V14 M4 14H8.5L10 16.5H14L15.5 14H20 M12 3.5V11.5 M8.5 8L12 11.5L15.5 8",
  wait: "M7 3.5H17 M7 20.5H17 M8 3.5V5.5C8 8.5 16 9 16 12S8 15.5 8 18.5V20.5 M16 3.5V5.5C16 8.5 8 9 8 12S16 15.5 16 18.5V20.5",
  render: "M3 4H21V16H3Z M8.5 20.5H15.5 M12 16V20.5",
  server: "M4 4H20V10H4Z M4 14H20V20H4Z M7.5 7H7.6 M7.5 17H7.6 M11 7H16.5 M11 17H16.5",
  clock: "M12 3A9 9 0 1 0 12 21A9 9 0 1 0 12 3Z M12 7V12L15.5 14",
  pass: "M5 12.5L10 17.5L19 7.5",
  fail: "M7 7L17 17 M17 7L7 17",
  step: "M12 7L17 12L12 17L7 12Z",
  order: "M9.5 6.5H20 M9.5 12H20 M9.5 17.5H20 M4.5 6.5H5.5 M4.5 12H5.5 M4.5 17.5H5.5",
  estimate: "M2.5 8.5H21.5V15.5H2.5Z M6.5 8.5V11.5 M10.5 8.5V12.5 M14.5 8.5V11.5 M18.5 8.5V12.5",
  choose:
    "M6.5 9.5A2.5 2.5 0 1 0 6.5 4.5A2.5 2.5 0 0 0 6.5 9.5Z M11.5 7H20.5 M6.5 19.5A2.5 2.5 0 1 0 6.5 14.5A2.5 2.5 0 0 0 6.5 19.5Z M11.5 17H20.5 M6.5 17V17.1",
} as const;

export type GlyphName = keyof typeof glyphPaths;

/**
 * Kind rules, first match wins. Each rule tests the step id first (ids are English in every
 * locale), then the label. Keep wide words (send, read, write) after the narrow ones.
 */
const rules: readonly (readonly [GlyphName, RegExp])[] = [
  ["cpu", /\b(cpu|l1|l2|l3|core|processor|instruction|registers?)\b|cache hit/],
  ["memory", /\b(d?ram|memory|heap|hbm)\b/],
  ["disk", /\b(nvme|ssd|disk|flash|drive|hdd|tape)\b/],
  ["cache", /\b(redis|memcached?|cache)\b/],
  ["dns", /\b(dns|resolve|host ?name|domain)\b/],
  ["satellite", /\b(geo|geostationary|satellites?|orbit|laser|leo)\b/],
  ["globe", /\b(cdn|edge|ocean|atlantic|pacific|asia|subsea|continent|planet|region)\b/],
  ["wireless", /\b(microwave|radio|wireless|mobile|cell|tower|antenna|wi-?fi|5g|4g)\b/],
  ["fiber", /\b(fiber|fibre|cable|glass)\b/],
  ["network", /\b(round trip|rtt|network|tcp|udp|quic|packet|hop|rack|nic|connection|link)\b/],
  [
    "lock",
    /\b(tls|ssl|handshake|hello|certificate|cipher|encrypt\w*|proof|finished|pkce|s256|verifier|challenge|signature)\b/,
  ],
  ["key", /\b(keys?|prekeys?|secret|tokens?|derive|agree)\b/],
  ["vote", /\b(votes?|majority|quorum|term|candidate|election|ballot)\b/],
  ["leader", /\b(lead|leader|primary)\b/],
  ["pulse", /\b(heartbeats?|ping|health|monitor\w*)\b/],
  ["card", /\b(capture|settle\w*|refund\w*|payment|purchase|hold|charge|invoice)\b/],
  ["user", /\b(user|consent|authenticate|login|sign in|person|human)\b/],
  [
    "check",
    /\b(check|verify|validate|test|judge|observe|detect|compare|evaluat\w*|confirm|finish)\b/,
  ],
  ["deploy", /\b(deploy|release|ship|rollout|canary|launch)\b/],
  ["switch", /\b(switch|route|traffic|redirect|failover|reroute)\b/],
  ["remove", /\b(remove|drain|stop|delete|contract|drop|evict|purge)\b/],
  ["recover", /\b(recover|restart|retry|crash|resume|rebuild)\b/],
  [
    "database",
    /\b(database|db|sql|postgres|table|columns?|rows?|schema|backfill|index\w*|query)\b/,
  ],
  ["create", /\b(create|new|prepare|define|add|open|init\w*|start|make)\b/],
  ["write", /\b(write|record|save|commit|store|publish|upload|persist|log|append)\b/],
  ["read", /\b(read|fetch|download|load|scan|lookup|get)\b/],
  ["send", /\b(send|sends|request|message|emit|forward|push|issue)\b/],
  ["receive", /\b(receive|receives|response|reply|ack|acknowledge|deliver\w*)\b/],
  ["wait", /\b(wait|queue|timeout|delay|window|backoff|sleep|idle)\b/],
  ["render", /\b(render|page|display|paint|browser|screen)\b/],
  ["server", /\b(work|run|process|compute|execute|server|job|worker)\b/],
  ["clock", /\b(local|clock|time|timer)\b/],
];

const words = (text: string) => text.toLowerCase().replace(/[-_]+/g, " ");

/** The glyph for one step: from its id, else from its label, else the neutral step mark. */
export function stepGlyph(id: string, label = ""): GlyphName {
  for (const text of [words(id), words(label)]) {
    if (!text) continue;
    for (const [glyph, pattern] of rules) if (pattern.test(text)) return glyph;
  }
  return "step";
}
