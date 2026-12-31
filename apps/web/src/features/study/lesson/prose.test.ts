import { describe, expect, it } from "vitest";
import { lessonHtml } from "./prose";

const sides = (html: string) =>
  [...html.matchAll(/<t[hd](?: [^>]*)?>/gu)].map(([tag]) => tag.includes('data-side="end"'));

describe("the text of a lesson", () => {
  it("lines up a column of numbers with its heading", () => {
    const html = lessonHtml(
      "| Tier | Rate | Note |\n|---|---|---|\n| Cache | 100 GB/s | 1 per node |\n| Disk | - | many |\n| Net | 1,024 GB/s | few |",
    );
    expect(sides(html)).toEqual(Array.from({ length: 4 }, () => [false, true, false]).flat());
  });
  it("lines up powers of ten and leaves ranges and sums as text", () => {
    expect(
      sides(
        lessonHtml(
          "| A | B | C |\n|---|---|---|\n| $3.4 \\cdot 10^{36}$ | 5 to 15 min | $a+1=3$ |",
        ),
      ),
    ).toEqual([true, false, false, true, false, false]);
  });
  it("keeps the side that the author chose", () => {
    const html = lessonHtml("| A | B |\n|---|:-:|\n| x | 3 |");
    expect(html).toContain('<td data-side="center">3</td>');
  });
  it("gives a block of code its frame", () => {
    expect(lessonHtml("```sql\nSELECT 1\n```")).toBe(
      '<div class="study-code-box"><pre tabindex="0"><code>SELECT 1</code></pre></div>',
    );
  });
});
