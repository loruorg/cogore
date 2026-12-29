import type { APIRoute } from "astro";
import { rssDocument } from "../../features/blog/blog";
import { loadPosts } from "../../features/blog/collection";
import { messagesFor } from "../../lib/i18n";

export const GET: APIRoute = async () => {
  const { t } = await messagesFor("en");
  const body = rssDocument(await loadPosts(), {
    title: t("blog.feedTitle"),
    description: t("blog.lead"),
  });
  return new Response(body, { headers: { "Content-Type": "application/rss+xml; charset=utf-8" } });
};
