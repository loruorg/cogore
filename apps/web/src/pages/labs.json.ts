import { labs } from "../features/labs/registry";
import { site } from "../features/study/seo";

/** Every lab, for the note and page plugins. They read the field names, so never rename one. */
export const GET = () =>
  Response.json(
    labs.map(({ id, title, goal, track, height }) => ({
      id,
      title,
      goal,
      track,
      height,
      url: `${site}/labs/${id}`,
      embed: `${site}/embed/labs/${id}`,
    })),
  );
