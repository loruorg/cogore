import { graphFile } from "../../features/review/build";

export const GET = () => Response.json(graphFile());
