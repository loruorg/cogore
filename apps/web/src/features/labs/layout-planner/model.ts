// Balanced 80-layer model, 64 microbatches of 2048 tokens. The budget
// reserves 8 GB per GPU for activations and scratch. No optimizer sharding.
// Serialized ring transfers. Stage boundaries send a full hidden state in
// each direction. Ignore latency, contention and the final optimizer update.
export function layout(tp: number, pp: number) {
  const dp = 64 / (tp * pp);
  if (!Number.isInteger(dp) || !Number.isInteger(80 / pp) || !Number.isInteger(64 / dp))
    throw new RangeError("Invalid mesh");
  const params = 70e9;
  const hidden = 2 * 2048 * 8192;
  const mb = 64 / dp;
  const compute = (6 * params * 2048) / (tp * pp * 400e12);
  const tensor = (((4 * 80) / pp) * hidden * 2 * (tp - 1)) / tp / (tp <= 8 ? 400e9 : 50e9);
  const boundary = pp > 1 ? (2 * hidden) / 50e9 : 0;
  const sync = (((2 * (dp - 1)) / dp) * ((2 * params) / (tp * pp))) / 50e9;
  const seconds = (mb + pp - 1) * (compute + tensor + boundary) + sync;
  const gb = (params * 16) / (tp * pp) / 1e9 + 8;
  return { gb, dp, seconds, mb, tensor, sync };
}
