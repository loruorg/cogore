import type { APIRoute, GetStaticPaths } from "astro";
import { sitemapDocument, sitemapGroups } from "../lib/routes";

export const getStaticPaths: GetStaticPaths = () =>
  sitemapGroups().map((group) => ({
    params: { group: group.key },
    props: { routes: group.routes },
  }));

export const GET: APIRoute = ({ props }) =>
  new Response(sitemapDocument(props.routes), {
    headers: { "Content-Type": "application/xml; charset=utf-8" },
  });
