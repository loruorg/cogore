import { createPathPlayRegistry, type PathPlayBuild } from "./path-play";

type BuildImportMeta = ImportMeta & {
  glob<T>(pattern: string, options: { eager: true }): Record<string, T>;
};
// The publisher writes these modules only after native author and closure checks.
const builds = (import.meta as BuildImportMeta).glob<PathPlayBuild>("./path-builds/*.ts", {
  eager: true,
});
export const pathPlay = createPathPlayRegistry(Object.values(builds));
