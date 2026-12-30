import type { BuiltChallenge } from "@cogore/schema";

/**
 * A challenge in the props of its page. A built stage repeats the level of its spec, which
 * is most of the page size, so the props leave out each repeat.
 */
export interface PackedChallenge extends Omit<BuiltChallenge, "stages"> {
  stages: Record<string, Omit<BuiltChallenge["stages"][string], "spec"> & StageSpec>;
}
interface StageSpec {
  /** Only when it differs from the level of the spec. */
  spec?: BuiltChallenge["stages"][string]["spec"];
}

export function packChallenge(challenge: BuiltChallenge): PackedChallenge {
  const levels = new Map(challenge.spec.stages.map(({ id, level }) => [id, JSON.stringify(level)]));
  return {
    ...challenge,
    stages: Object.fromEntries(
      Object.entries(challenge.stages).map(([id, stage]) => {
        if (JSON.stringify(stage.spec) !== levels.get(id)) return [id, stage];
        const { spec: _repeat, ...rest } = stage;
        return [id, rest];
      }),
    ),
  };
}

export function unpackChallenge(packed: PackedChallenge): BuiltChallenge {
  const levels = new Map(packed.spec.stages.map(({ id, level }) => [id, level]));
  return {
    ...packed,
    stages: Object.fromEntries(
      Object.entries(packed.stages).map(([id, stage]) => {
        const spec = stage.spec ?? levels.get(id);
        if (!spec) throw new Error(`The challenge has no level for stage ${id}.`);
        return [id, { ...stage, spec }];
      }),
    ),
  };
}
