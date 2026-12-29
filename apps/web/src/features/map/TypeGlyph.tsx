/**
 * One glyph per level type, in the Footprints style (24-unit grid, 1.75 stroke, round
 * caps). The map, the daily card and the challenge stages use the same set, so a type
 * reads the same everywhere. Decoration only: the type name is always in the text.
 */
const glyphs: Record<string, string> = {
  build: "M4 13.5H11V20H4ZM13 13.5H20V20H13ZM8.5 4H15.5V10.5H8.5Z",
  fix: "M15 4A5 5 0 1 0 20 9H16.5L15 7.5ZM11.5 12.5L5 19",
  tune: "M4 7H13M17 7H20M4 17H7M11 17H20M15 5V9M9 15V19",
  estimate:
    "M5 9.5C7 7.5 9.5 7.5 12 9.5S17 11.5 19 9.5M5 15.5C7 13.5 9.5 13.5 12 15.5S17 17.5 19 15.5",
  order: "M4 6H13M4 12H10M4 18H7M17 5V19M14 16L17 19L20 16",
  choose:
    "M12 20V14L7 9M12 14L17 9M7 9A2 2 0 1 1 7 5A2 2 0 1 1 7 9ZM17 9A2 2 0 1 1 17 5A2 2 0 1 1 17 9Z",
  survive: "M12 3.5L19 6.5V12C19 16 16 19 12 20.5C8 19 5 16 5 12V6.5Z",
};

/** The glyph path of a level type. Unknown types get the build glyph. */
export const typeGlyph = (type: string): string => glyphs[type] ?? (glyphs.build as string);

export function TypeGlyph({
  type,
  className = "type-glyph",
}: {
  type: string;
  className?: string;
}) {
  return (
    <svg
      className={className}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.75"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={typeGlyph(type)} />
    </svg>
  );
}
