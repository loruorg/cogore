export type E2EOrigins = {
  schema: 1;
  primary: string;
  secondary: string;
  packs: string;
  api: "http://localhost:8081";
};
export type E2EOriginEnvironment = Record<string, string | undefined>;
export function checkE2EOrigins(record: unknown, env?: E2EOriginEnvironment): E2EOrigins;
export function resolveE2EOrigins(env?: E2EOriginEnvironment): E2EOrigins;
export function e2eOriginEnvironment(
  record: E2EOrigins,
  env?: E2EOriginEnvironment,
): E2EOriginEnvironment;
export function probeE2EOrigins(record: E2EOrigins): Promise<void>;
export function testStorage(env: E2EOriginEnvironment): Record<string, string>;
