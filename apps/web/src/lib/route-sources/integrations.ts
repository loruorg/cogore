import { newestUpdate } from "../../features/guides/guides";
import { readGuides } from "../../features/guides/sources";
import type { RouteSource } from "../routes-shared";

/** The integration list and the deck list. Both change with the guides of the integrations. */
export const routes: RouteSource = () => {
  const lastModified = newestUpdate(readGuides().filter(({ data }) => data.service));
  return ["/integrations", "/decks"].map((path) => ({
    path,
    locale: "en" as const,
    type: "guide" as const,
    indexPolicy: "index" as const,
    ...(lastModified ? { lastModified } : {}),
  }));
};
