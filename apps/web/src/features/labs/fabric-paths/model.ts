// Two leaf pairs. Two independent 50 GB/s uplinks per leaf.
// Each flow offers 50 GB/s. Flows on the same uplink share it equally.
// The two switch paths within a pair have matching ingress and egress.
export const rails = 0b1010;
export function fabric(routes: number, cut: boolean) {
  const flows = Array.from({ length: 4 }, (_, i) => ({
    leaf: Math.floor(i / 2),
    spine: (routes >> i) & 1,
  }));
  const paths = flows.map(({ leaf, spine }) => {
    const load = flows.filter((f) => f.leaf === leaf && f.spine === spine).length;
    const down = cut && leaf === 0 && spine === 0;
    return { leaf, spine, load, rate: down ? 0 : 50 / load };
  });
  const rate = paths.reduce((sum, p) => sum + p.rate, 0);
  const blocked = paths.filter((p) => p.rate === 0).length;
  return { paths, rate, blocked, limit: cut ? 150 : 200 };
}
