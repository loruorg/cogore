type Triple = readonly [number, number, number];

function linear(value: number): number {
  return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
}

export function linearRgb(hex: string): Triple {
  if (!/^#[0-9a-f]{6}$/i.test(hex)) throw new Error("Expected a six-digit color.");
  return [
    linear(Number.parseInt(hex.slice(1, 3), 16) / 255),
    linear(Number.parseInt(hex.slice(3, 5), 16) / 255),
    linear(Number.parseInt(hex.slice(5, 7), 16) / 255),
  ];
}

export function contrastRatio(first: string, second: string): number {
  const luminance = (hex: string) => {
    const [r, g, b] = linearRgb(hex);
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const a = luminance(first),
    b = luminance(second);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

/** Machado 2009, full severity. Matrices act on linear sRGB. */
export const colorVisionMatrices: Record<string, readonly [Triple, Triple, Triple]> = {
  protanopia: [
    [0.152286, 1.052583, -0.204868],
    [0.114503, 0.786281, 0.099216],
    [-0.003882, -0.048116, 1.051998],
  ],
  deuteranopia: [
    [0.367322, 0.860646, -0.227968],
    [0.280085, 0.672501, 0.047413],
    [-0.01182, 0.04294, 0.968881],
  ],
  tritanopia: [
    [1.255528, -0.076749, -0.178779],
    [-0.078411, 0.930809, 0.147602],
    [0.004733, 0.691367, 0.3039],
  ],
};

function oklab([r, g, b]: Triple): Triple {
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

export function colorVisionDistance(first: string, second: string, model: string): number {
  const matrix = colorVisionMatrices[model];
  if (!matrix) throw new Error("Unknown color vision model.");
  const transform = (hex: string): Triple => {
    const [r, g, b] = linearRgb(hex);
    const row = ([x, y, z]: Triple) => Math.max(0, Math.min(1, x * r + y * g + z * b));
    return oklab([row(matrix[0]), row(matrix[1]), row(matrix[2])]);
  };
  const a = transform(first),
    b = transform(second);
  return Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
}
