import { llmsDocument } from "../lib/routes";
import { siteCounts } from "../lib/site-counts";

export function GET() {
  return new Response(llmsDocument(siteCounts(), import.meta.env.PUBLIC_SOURCE_URL), {
    headers: { "Content-Type": "text/plain; charset=utf-8" },
  });
}
