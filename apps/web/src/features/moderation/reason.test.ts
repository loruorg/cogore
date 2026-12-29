import { describe, expect, it } from "vitest";
import { reportReason } from "./reason";

describe("report reason", () => {
  it("uses the server's scalar limit for non-BMP and mixed text", () => {
    expect(reportReason("x".repeat(1000))).toHaveLength(1000);
    expect(reportReason("𠀀".repeat(1000))).toBe("𠀀".repeat(1000));
    expect(reportReason(`𠀀${"x".repeat(1000)}`)).toBeNull();
  });
  it("requires text and retains internal text without an HTML rewrite", () => {
    expect(reportReason("  \n\t")).toBeNull();
    expect(reportReason("  <script> private reason\nnext line  ")).toBe(
      "<script> private reason\nnext line",
    );
  });
});
