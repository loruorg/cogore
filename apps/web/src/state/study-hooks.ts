import { useEffect, useSyncExternalStore } from "react";
import { loadStudy, type StudySnapshot, studySnapshot, subscribeStudy } from "./study";

const empty: StudySnapshot = { ready: false, lessons: new Map(), steps: new Set() };
/** The study progress in a React island. `ready` is false on the server and until the first read. */
export function useStudy(): StudySnapshot {
  const value = useSyncExternalStore(subscribeStudy, studySnapshot, () => empty);
  useEffect(() => {
    void loadStudy();
  }, []);
  return value;
}
