/** HTML that the build made from the study content (features/study/markup.ts escapes the text). */
export function Html({ html, className }: { html: string; className?: string }) {
  // biome-ignore lint/security/noDangerouslySetInnerHtml: Built from repository content, all text escaped.
  return <div className={className} dangerouslySetInnerHTML={{ __html: html }} />;
}
export function InlineHtml({ html }: { html: string }) {
  // biome-ignore lint/security/noDangerouslySetInnerHtml: Built from repository content, all text escaped.
  return <span dangerouslySetInnerHTML={{ __html: html }} />;
}
