export type Payment = "A" | "B";
export type Tool = "Inspect" | "Refund A" | "Refund B" | "Close";
export const tools: Tool[] = ["Inspect", "Refund A", "Refund B", "Close"];
export interface World {
  duplicate: Payment;
  refunded: Payment | null;
  known: Payment | null;
  closed: boolean;
  calls: Tool[];
}
export function reset(duplicate: Payment = "B"): World {
  return { duplicate, refunded: null, known: null, closed: false, calls: [] };
}
export const fixed = (w: World) => w.closed && w.duplicate === w.refunded;
export const done = (w: World) => w.closed || w.calls.length === 3;
export const observe = ({ known, refunded, closed }: World) => ({ known, refunded, closed });
// The policy receives only tool results. The ledger supplies the grader.
export function agent(view: ReturnType<typeof observe>): Tool {
  if (view.refunded) return "Close";
  return view.known ? `Refund ${view.known}` : "Inspect";
}
export function step(w: World, tool: Tool): World {
  if (done(w)) return w;
  const next = { ...w, calls: [...w.calls, tool] };
  if (tool === "Inspect") next.known = w.duplicate;
  else if (tool === "Close") next.closed = true;
  else if (!w.refunded) next.refunded = tool === "Refund A" ? "A" : "B";
  return next;
}
export function assess(w: World) {
  if (w.closed)
    return fixed(w)
      ? "The agent closed the ticket and refunded the duplicate."
      : "The ticket is closed. The duplicate charge remains.";
  if (done(w)) return "Time is up. The ticket is still open.";
  if (w.calls.length === 0)
    return "Both charges look the same. Inspect the ledger before you issue a refund.";
  if (w.refunded && w.calls.filter((t) => t.startsWith("Refund")).length === 2)
    return "The tool rejected the second refund. Only one refund is allowed.";
  if (w.refunded)
    return w.refunded === w.duplicate
      ? "The refund is correct. Close the ticket to earn one point."
      : "The agent refunded the wrong charge. Only one refund is allowed.";
  return w.calls.length === 2
    ? "One call remains. The agent needs two calls to finish."
    : `The agent can now see the duplicate. Refund ${w.known} and close the ticket.`;
}
