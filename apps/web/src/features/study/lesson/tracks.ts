import { fill } from "../../../lib/fill";
import { loadStudy, type StudySnapshot, studyOwner, subscribeStudy } from "../../../state/study";
import { studyDb } from "../../../state/study-db";
import { currentPath } from "../path/current";
import type { pathTracks } from "./path-tracks";

export function trackFor(
  paths: ReturnType<typeof pathTracks>,
  current: string | null,
  available: Set<string>,
  finished: (id: string) => boolean,
) {
  const path =
    paths.find((p) => p.id === current) ?? paths.find((p) => p.id === "pretraining") ?? paths[0];
  const lessons = path?.lessons.filter(([, track]) => available.has(track));
  return lessons?.find(([id]) => !finished(id))?.[1] ?? lessons?.[0]?.[1] ?? [...available][0];
}

export function startTracks(root: HTMLElement, draw?: (study: StudySnapshot) => void) {
  const groups = [...root.querySelectorAll<HTMLDetailsElement>("[data-track]")];
  const paths = JSON.parse(root.dataset.paths ?? "[]") as ReturnType<typeof pathTracks>;
  const available = new Set(groups.map((group) => group.id));
  const labs = root.hasAttribute("data-labs");
  // The labs are a gallery where there is room for the pictures.
  const gallery = labs && matchMedia("(min-width: 680px)").matches;
  let initial = true;
  function reveal() {
    const target = groups.find((group) => group.id === location.hash.slice(1));
    if (!target || target.hidden) return false;
    target.open = true;
    target.scrollIntoView();
    return true;
  }
  addEventListener("hashchange", reveal);
  const refresh = async () => {
    const study = await loadStudy();
    const finished = (id: string) => {
      const status = study.lessons.get(id)?.status;
      return status === "done" || status === "skipped";
    };
    const done = new Set<string>();
    if (labs) {
      const rows = await (await studyDb()).list(studyOwner(), "setting");
      for (const { key } of rows) {
        if (key.startsWith("lab:")) done.add(key.slice(4));
      }
    }
    const current = available.has(location.hash.slice(1))
      ? location.hash.slice(1)
      : trackFor(paths, currentPath(), available, finished);
    for (const group of groups) {
      if (initial && !gallery && !root.hasAttribute("data-filtered"))
        group.open = group.id === current;
      let count = 0;
      for (const row of group.querySelectorAll<HTMLElement>("[data-lesson-row], [data-lab-row]")) {
        if (labs ? done.has(row.dataset.labRow ?? "") : finished(row.dataset.lessonRow ?? ""))
          count++;
      }
      const value = group.querySelector("[data-done-count]");
      const progress = group.querySelector<HTMLElement>("[data-progress]");
      if (value) value.textContent = String(count);
      if (progress) progress.textContent = fill(progress.dataset.progress ?? "", { done: count });
    }
    draw?.(study);
    if (initial) reveal();
    initial = false;
  };
  void refresh();
  subscribeStudy(() => void refresh());
}
