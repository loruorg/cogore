// One warp, one 4-byte load per lane. Count aligned 32-byte sectors
// touched by this instruction before any cache reuse.
export function access(stride: number, offset: number) {
  const words = Array.from({ length: 32 }, (_, lane) => offset + lane * stride);
  const sectors = new Set(words.map((word) => Math.floor(word / 8)));
  return { words, sectors, bytes: 32 * sectors.size, efficiency: 4 / sectors.size };
}
