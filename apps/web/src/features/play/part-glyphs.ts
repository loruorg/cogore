/**
 * Part glyphs for the dock cards: one 24-unit path per part family, in the stroke style of
 * the UI icon set (round caps, mostly 0, 45 and 90 degree segments).
 */
const families: Record<string, string> = {
  // A bolt: answers fast from memory.
  caches: "M13 3L6 13H11.5L10.5 21L18 10.5H12.5Z",
  // Stacked disks.
  relational:
    "M5 6.5C5 4.8 19 4.8 19 6.5V17.5C19 19.2 5 19.2 5 17.5ZM5 6.5C5 8.2 19 8.2 19 6.5M5 12C5 13.7 19 13.7 19 12",
  "other-dbs":
    "M5 6.5C5 4.8 19 4.8 19 6.5V17.5C19 19.2 5 19.2 5 17.5ZM5 6.5C5 8.2 19 8.2 19 6.5M5 12C5 13.7 19 13.7 19 12",
  // Code brackets.
  services: "M8.5 6L3.5 12L8.5 18M15.5 6L20.5 12L15.5 18M13.5 5L10.5 19",
  // A queue of messages.
  messaging: "M4 6H20M4 12H20M4 18H13M17 16L20 18L17 20",
  // One input split to two outputs.
  network: "M3 12H9M9 12L15 6H21M9 12L15 18H21M18 3L21 6L18 9M18 15L21 18L18 21",
  // A globe.
  edge: "M12 3A9 9 0 1 0 12.01 3ZM3 12H21M12 3C8.5 7 8.5 17 12 21M12 3C15.5 7 15.5 17 12 21",
  // A screen.
  clients: "M4 5H20V15H4ZM9 19H15M12 15V19",
  // A box.
  storage: "M4 7L12 3L20 7V17L12 21L4 17ZM4 7L12 11L20 7M12 11V21",
  // A shield.
  security: "M12 3L19 6V11C19 15.5 16 19 12 21C8 19 5 15.5 5 11V6Z",
  // A pulse line.
  observability: "M3 12H7L10 6L14 18L17 12H21",
  // Gears turn work into results.
  processing:
    "M12 8A4 4 0 1 0 12.01 8ZM12 3V5M12 19V21M3 12H5M19 12H21M5.6 5.6L7 7M17 17L18.4 18.4M5.6 18.4L7 17M17 7L18.4 5.6",
  // A spark.
  "llm-and-agents": "M12 3L13.8 10.2L21 12L13.8 13.8L12 21L10.2 13.8L3 12L10.2 10.2Z",
  ml: "M12 3L13.8 10.2L21 12L13.8 13.8L12 21L10.2 13.8L3 12L10.2 10.2Z",
  // Linked blocks.
  chain: "M4 9H10V15H4ZM14 9H20V15H14ZM10 12H14",
  finance: "M4 7H20V17H4ZM4 11H20M7 14H10",
  "real-time": "M5 12A7 7 0 0 1 19 12M8 12A4 4 0 0 1 16 12M12 12V20",
  external: "M14 4H20V10M20 4L11 13M18 14V20H4V6H10",
  hosts: "M4 4H20V10H4ZM4 14H20V20H4ZM7 7H7.1M7 17H7.1",
};
const fallback = "M7 4H17L20 7V17L17 20H7L4 17V7Z";

/** The glyph path of a part family. */
export function partGlyph(family: string | undefined): string {
  return (family && families[family]) || fallback;
}
