/** Give an estimate room on both sides without putting the answer at the middle. */
export function scaleFor(answer: number, tolerance: number) {
  const size = Math.abs(answer);
  const decade = size ? 10 ** Math.floor(Math.log10(size)) : 1;
  const log = size > 0 && (size < 0.1 || size >= 100);
  const lower = log ? decade / 10 : 0;
  const upper = size ? (size < 2 * decade ? 3 : size < 5 * decade ? 6 : 10) * decade : 1;
  const min = answer <= 0 ? -upper : lower;
  const max = answer < 0 ? -lower : upper;
  const steps = 1000;
  const valueAt = (position: number) => {
    const fraction = Math.min(1, Math.max(0, position / steps));
    const n = log ? min * (max / min) ** fraction : min + fraction * (max - min);
    // A slider tick can stand for an exact count or a narrow tolerance.
    const value = Number(n.toPrecision(4));
    const radius = log ? Math.abs(value * Math.log(max / min)) : max - min;
    if (Math.abs(value - answer) <= radius / steps && tolerance < 0.01) return answer;
    return value;
  };
  const positionOf = (value: number) => {
    const clamped = Math.min(max, Math.max(min, value));
    return Math.round(
      steps * (log ? Math.log(clamped / min) / Math.log(max / min) : (clamped - min) / (max - min)),
    );
  };
  return { min, max, steps, valueAt, positionOf, log };
}
