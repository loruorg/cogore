/** Match the server's Unicode scalar limit. Drafts stay in component memory. */
export function reportReason(input: string): string | null {
  const reason = input.trim();
  return reason && Array.from(reason).length <= 1000 ? reason : null;
}
