import { workshopFeed } from "../features/workshops/feed";

export const GET = () => Response.json(workshopFeed());
