export function verifierSources(root: string): Record<string, string>;
export function buildChallengeVerifier(options: {
  root: string;
  env?: NodeJS.ProcessEnv;
  run?: (command: string, args: readonly string[], options: object) => unknown;
}): unknown;
export function verifyChallengeRelease(options: {
  root: string;
  pack: string;
  input: string;
  dated: string;
  run?: (command: string, args: readonly string[], options: object) => unknown;
}): void;
