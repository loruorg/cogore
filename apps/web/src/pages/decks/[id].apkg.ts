import type { APIRoute, GetStaticPaths } from "astro";
import { courseDecks, type Deck, deckFile } from "../../features/review/decks";

export const getStaticPaths = (() =>
  courseDecks().map((deck) => ({
    params: { id: deck.id },
    props: { deck },
  }))) satisfies GetStaticPaths;

export const GET: APIRoute<{ deck: Deck }> = async ({ props }) =>
  new Response(new Uint8Array(await deckFile(props.deck)), {
    headers: { "content-type": "application/octet-stream" },
  });
