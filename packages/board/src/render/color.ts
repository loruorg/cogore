export type Rgba = readonly [number, number, number, number];

const byte = (value: number) => Math.round(Math.max(0, Math.min(255, value))) / 255;

/** Resolved board tokens use sRGB hex or rgb(). No canvas or GPU readback is needed. */
export function boardColor(input: string): Rgba {
  const css = input.trim().toLowerCase();
  if (css === "transparent") return [0, 0, 0, 0];
  if (/^#[\da-f]{3,4}$/.test(css)) {
    const values = [...css.slice(1)].map((digit) => Number.parseInt(digit + digit, 16) / 255);
    return [values[0] ?? 0, values[1] ?? 0, values[2] ?? 0, values[3] ?? 1];
  }
  if (/^#(?:[\da-f]{6}|[\da-f]{8})$/.test(css))
    return [
      Number.parseInt(css.slice(1, 3), 16) / 255,
      Number.parseInt(css.slice(3, 5), 16) / 255,
      Number.parseInt(css.slice(5, 7), 16) / 255,
      css.length === 9 ? Number.parseInt(css.slice(7, 9), 16) / 255 : 1,
    ];
  const match = /^rgba?\(([^()]*)\)$/.exec(css);
  if (match?.[1]) {
    const body = match[1];
    let channels: string[], alpha: string | undefined;
    if (body.includes(",")) {
      const fields = body.split(",").map((field) => field.trim());
      if (!body.includes("/") && (fields.length === 3 || fields.length === 4)) {
        channels = fields.slice(0, 3);
        alpha = fields[3];
      } else channels = [];
    } else {
      const fields = body.split("/");
      channels = fields.length <= 2 ? (fields[0]?.trim().split(/\s+/) ?? []) : [];
      alpha = fields[1]?.trim();
    }
    const number = (text: string, scale: number) => {
      if (!/^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:e[+-]?\d+)?%?$/.test(text)) return Number.NaN;
      return Number.parseFloat(text) * (text.endsWith("%") ? scale / 100 : 1);
    };
    if (channels.length === 3) {
      const rgb = channels.map((channel) => number(channel, 255));
      const a = alpha === undefined ? 1 : number(alpha, 1);
      if (rgb.every(Number.isFinite) && Number.isFinite(a))
        return [byte(rgb[0] ?? 0), byte(rgb[1] ?? 0), byte(rgb[2] ?? 0), byte(a * 255)];
    }
  }
  throw new Error("The board needs a resolved sRGB hex or rgb color.");
}
