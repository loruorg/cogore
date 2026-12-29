/**
 * Footprints: the UI icon set. Drawn on a 24-unit grid with one 1.75 stroke,
 * only 0, 45 and 90 degree segments, round caps and joins, like board traces.
 */
const paths = {
  back: "M14 5L7 12L14 19",
  forward: "M10 5L17 12L10 19",
  close: "M6 6L18 18M18 6L6 18",
  pass: "M5 12L10 17L19 8",
  fail: "M7 7L17 17M17 7L7 17",
  run: "M8 5L15 12L8 19Z",
  pause: "M8 5V19M16 5V19",
  step: "M6 5L13 12L6 19ZM17 5V19",
  undo: "M9 6L5 10L9 14M5 10H15L19 14V19",
  redo: "M15 6L19 10L15 14M19 10H9L5 14V19",
  hint: "M9 3H15L19 7V13L15 17H9L5 13V7ZM10 21H14M12 7V11M12 13.5V13.6",
  more: "M5 12H5.1M12 12H12.1M19 12H19.1",
  plus: "M12 5V19M5 12H19",
  minus: "M5 12H19",
  fit: "M4 9V4H9M15 4H20V9M20 15V20H15M9 20H4V15",
  part: "M7 4H17L20 7V17L17 20H7L4 17V7ZM8 9H11M1 9H4M1 15H4M20 9H23M20 15H23",
  connect: "M4 16H9L15 10H20M4 14V18M20 8V12",
  inspect: "M9 3H14L18 7V12L14 16H9L5 12V7ZM15 15L21 21",
  keys: "M3 6H21V18H3ZM7 10H7.1M11 10H11.1M15 10H15.1M8 14H16",
  share: "M8 16L18 6M10 6H18V14",
  reset: "M19 12V15L15 19H9L5 15V9L9 5H15L18 8M18 3V8H13",
  file: "M6 3H14L19 8V21H6ZM14 3V8H19",
  download: "M12 4V15M7 10L12 15L17 10M5 20H19",
  upload: "M12 20V9M7 14L12 9L17 14M5 4H19",
  list: "M8 6H20M8 12H20M8 18H20M4 6H4.1M4 12H4.1M4 18H4.1",
  lock: "M8 10V7L10 5H14L16 7V10M6 10H18V20H6ZM12 14V16",
  tune: "M4 7H13M17 7H20M4 17H7M11 17H20M15 5V9M9 15V19",
  board: "M4 4H20V20H4ZM8 9H12L15 12H17M8 15H10M8 9H8.1M17 12H17.1M8 15H8.1",
} as const;

export type IconName = keyof typeof paths;

export function Icon({ name, label }: { name: IconName; label?: string }) {
  return (
    <svg
      className="icon"
      viewBox="0 0 24 24"
      width="20"
      height="20"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.75"
      strokeLinecap="round"
      strokeLinejoin="round"
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
    >
      <path d={paths[name]} />
    </svg>
  );
}
