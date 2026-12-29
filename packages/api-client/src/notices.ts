/** Keep the complete SQL bigint range exact in browser requests. */
export function isNoticeGeneration(value: unknown): value is string {
  return (
    typeof value === "string" &&
    /^(0|[1-9][0-9]{0,18})$(?![\s\S])/.test(value) &&
    (value.length < 19 || value <= "9223372036854775807")
  );
}
