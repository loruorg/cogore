import { robotsDocument } from "../lib/routes";

export function GET() {
  return new Response(robotsDocument, { headers: { "Content-Type": "text/plain; charset=utf-8" } });
}
