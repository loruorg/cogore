import { cluster, readPlan } from "./cluster";
import { setupCode } from "./replay";

export function mountCompactRun(root: HTMLElement) {
  const form = root.querySelector("form");
  if (!form) return;
  const picture = cluster(root, true);
  const update = () => picture.show(readPlan(form), 0, 10);
  form.addEventListener("change", update);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    location.assign(`/run?start=${setupCode(readPlan(form))}`);
  });
  update();
}
