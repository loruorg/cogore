/**
 * The kit of the stage pictures. Each one is 480 by 280 on a grid of 40, and text is always the
 * same square block. The markup draws the still, which is the end of the story. The keyframes move
 * the parts while the stage is on the screen (stages.css).
 */
export interface Picture {
  art: string;
  keyframes: string;
  seconds: number;
}

export const cell = 40;
export const size = 32;

/** The motion of a part at one second of the loop. The curve leads to the next key. */
type Key = readonly [at: number, style: string, curve?: string];

export const ease = {
  move: "var(--ease-in-out)",
  out: "var(--ease-out)",
  /** Goes a little too far and comes back. */
  land: "cubic-bezier(.5,0,.25,1.22)",
  pop: "cubic-bezier(.3,1.7,.5,1)",
  /** Free fall from rest. */
  fall: "cubic-bezier(.333,0,.667,.333)",
} as const;

export const to = (x: number, y: number, more = "") =>
  `transform:translate(${round(x)}px,${round(y)}px)${more && ` ${more}`}`;
export const round = (value: number) => Number(value.toFixed(2));

export function film(name: string, seconds: number) {
  const tracks: string[] = [];
  return {
    /**
     * The attributes of a moving part. The first key holds from the start of the loop and the last
     * one to its end. `still` is the style without motion.
     */
    part(keys: readonly Key[], still = "") {
      const id = `${name}-${tracks.length}`;
      const steps = keys.map(([at, style, curve], index) => {
        const percent = `${round((100 * at) / seconds)}%`;
        const ends = [
          index === 0 && at > 0 && "0%",
          percent,
          index === keys.length - 1 && at < seconds && "100%",
        ].filter(Boolean);
        return `${ends.join()}{${style}${curve ? `;animation-timing-function:${curve}` : ""}}`;
      });
      tracks.push(`@keyframes ${id}{${steps.join("")}}`);
      return `data-move style="--k:${id}${still && `;${still}`}"`;
    },
    picture: (art: string): Picture => ({ art, seconds, keyframes: tracks.join("") }),
  };
}

export const block = (x: number, y: number, tone = "ink", more = "", side = size) =>
  `<rect class="${tone}" x="${round(x)}" y="${round(y)}" width="${side}" height="${side}" rx="${round(side / 4)}" ${more}/>`;
/** A place that holds blocks: a node, an answer, a slot of a batch. */
export const tray = (x: number, y: number, columns: number, rows: number, more = "") =>
  `<rect class="soft" x="${x}" y="${y}" width="${columns * cell + 8}" height="${rows * cell + 8}" rx="16" ${more}/>`;
export const line = (d: string, width: number, tone = "line", more = "") =>
  `<path class="${tone}" stroke-width="${width}" d="${d}" ${more}/>`;
export const times = <T>(count: number, make: (index: number) => T) =>
  Array.from({ length: count }, (_, index) => make(index));
