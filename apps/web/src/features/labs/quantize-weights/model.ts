export const initial = { peak: 8, clip: 100, perChannel: false };
export const limit = 7;
export function quantize({ peak, clip, perChannel }: typeof initial) {
  const rows = [
    [-0.92, -0.51, -0.28, 0.12, 0.48, 0.98],
    [-1.5, -0.81, -0.47, 0.55, 0.88, 1.62],
    [-2.1, -1.2, -0.32, 0.84, 2.3, peak],
  ];
  const maxima = rows.map((row) => Math.max(...row.map(Math.abs)));
  const channels = rows.map((row, i) => {
    const extent = ((perChannel ? (maxima[i] ?? 0) : Math.max(...maxima)) * clip) / 100;
    const scale = extent / limit;
    const weights = row.map((x) => {
      const code = Math.sign(x) * Math.min(limit, Math.round(Math.abs(x) / scale)) || 0;
      const y = code * scale;
      return { x, code, y, clipped: Math.abs(x) > extent, error: (x - y) ** 2 };
    });
    return { extent, scale, weights };
  });
  const all = channels.flatMap((c) => c.weights);
  return {
    channels,
    mse: all.reduce((sum, w) => sum + w.error, 0) / all.length,
    zeros: all.filter((w) => w.code === 0).length,
    clipped: all.filter((w) => w.clipped).length,
  };
}
