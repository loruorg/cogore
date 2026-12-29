/**
 * The node of one stage on a stage strip: a round pad with the stage number. A passed stage
 * is filled and carries a check badge; the final test is a rounded square with a flag. The
 * strip text says the same, so the pad is decoration for screen readers.
 */
export function StagePad({
  label,
  final = false,
  passed = false,
}: {
  label: string;
  final?: boolean;
  passed?: boolean;
}) {
  return (
    <span className="challenge-pad" data-final={final || undefined} aria-hidden="true">
      {final ? (
        <svg className="challenge-pad-glyph" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M6.5 20.5V4M6.5 4.5H17.5L15 8.75L17.5 13H6.5" />
        </svg>
      ) : (
        label
      )}
      {passed && (
        <svg className="challenge-pad-badge" viewBox="0 0 16 16" aria-hidden="true">
          <path d="M4.5 8.25L7 10.75L11.5 5.75" />
        </svg>
      )}
    </span>
  );
}

/** Difficulty as five short bars. The label is the accessible name. */
export function DifficultyBars({ value, label }: { value: number; label: string }) {
  return (
    <span className="challenge-difficulty" role="img" aria-label={label}>
      {[1, 2, 3, 4, 5].map((step) => (
        <span key={step} data-on={step <= value} />
      ))}
    </span>
  );
}
