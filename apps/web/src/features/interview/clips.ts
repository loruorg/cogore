import type { Clips } from "./data";
import manifest from "./voice.json";

// Only the selected round's hashes belong in an island. The manifest stays on the build host.
const groups = new Map<string, Clips>();
for (const [id, { hash }] of Object.entries(manifest)) {
  const slash = id.lastIndexOf("/");
  const group = id.slice(0, slash);
  const clips = groups.get(group) ?? {};
  clips[id.slice(slash + 1)] = hash;
  groups.set(group, clips);
}
export const clipsFor = (group: string): Clips => groups.get(group) ?? {};
