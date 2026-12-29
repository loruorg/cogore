type IdImportMeta = ImportMeta & {
  glob<T>(pattern: string, options: { eager: true; import: "default" }): Record<string, T>;
};
// Only checked IDs enter the normal worker. Engine and grade code load on demand.
const lists = (import.meta as IdImportMeta).glob<readonly string[]>("./path-builds/*.ids.json", {
  eager: true,
  import: "default",
});
const ids = new Set<string>();
for (const list of Object.values(lists)) {
  if (!Array.isArray(list)) throw new Error("The Path ID record is invalid.");
  for (const id of list) {
    if (
      typeof id !== "string" ||
      !/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(id) ||
      id.length > 128 ||
      ids.has(id)
    )
      throw new Error("A Path level ID is invalid or repeated.");
    ids.add(id);
  }
}
export const hasPathPlay = (id: string): boolean => ids.has(id);
