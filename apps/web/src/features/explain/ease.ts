/** The moves of the graphics, for keyframes and numbers that must agree at each moment. */

/** Smoothstep: a calm move from rest to rest. In CSS: cubic-bezier(.3333, 0, .6667, 1). */
export const ease = (t: number) => t * t * (3 - 2 * t);

/** Cubic: a move with more weight, slow at both ends and fast between them. */
export const heavy = (t: number) => (t < 0.5 ? 4 * t ** 3 : 1 - 4 * (1 - t) ** 3);
