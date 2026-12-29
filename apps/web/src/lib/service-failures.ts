export type PageService = "uploads" | "boards" | "offline" | "controls";
const failures = new Set<PageService>();
export function serviceFailed(service: PageService, failed: boolean) {
  const changed = failed ? !failures.has(service) : failures.has(service);
  if (failed) failures.add(service);
  else failures.delete(service);
  if (changed) document.dispatchEvent(new CustomEvent("cogore:service-failure"));
}
export function hasServiceFailure() {
  return failures.size > 0;
}
