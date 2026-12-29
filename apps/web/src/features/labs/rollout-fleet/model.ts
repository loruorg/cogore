export const gpus = 4,
  perGpu = 10,
  perRack = 4;
// Steady flow, even routing, one job at a time in each session.
// The trainer applies backpressure at its aggregate consumption rate.
export function pool(racks: number, ms: number) {
  const demand = perGpu * gpus;
  const sessions = racks * perRack;
  const supply = (sessions * 1000) / ms;
  const rate = Math.min(supply, demand);
  const active = (rate * ms) / 1000;
  const minimum = Math.ceil((demand * ms) / 1000 / perRack);
  return {
    sessions,
    supply,
    rate,
    active,
    idle: 1 - rate / demand,
    minimum,
    blocked: sessions - active,
  };
}
