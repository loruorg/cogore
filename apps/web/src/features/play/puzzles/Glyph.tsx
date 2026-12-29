import { type GlyphName, glyphPaths } from "./glyphs";

/** One monochrome puzzle glyph. It is decoration: the text next to it says the same thing. */
export function Glyph({ name, className }: { name: GlyphName; className?: string }) {
  return (
    <svg
      className={className ? `pz-glyph ${className}` : "pz-glyph"}
      viewBox="0 0 24 24"
      width="20"
      height="20"
      aria-hidden="true"
      focusable="false"
    >
      <path d={glyphPaths[name]} />
    </svg>
  );
}
