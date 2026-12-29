import { studyContent } from "../content";
import previous from "./previous.json";

/** Keep the old test pages so that a bookmark can still select a lesson or module. */
export function pathAddresses() {
  const { paths, courses } = studyContent();
  return [
    ...paths.map((path) => ({ params: { id: path.id }, props: { path } })),
    ...Object.entries(previous).map(([id, course]) => {
      const path = courses.find((item) => item.id === course);
      if (!path) throw new Error(`Restore the course ${course} for the old address /paths/${id}.`);
      return { params: { id }, props: { path } };
    }),
  ];
}
