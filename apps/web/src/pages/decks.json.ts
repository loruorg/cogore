import { deckList } from "../features/review/decks";

export const GET = () => Response.json(deckList());
