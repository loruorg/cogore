import { readFileSync } from "node:fs";

export type QuorumLevel = "quorum-04" | "quorum-28";
export function quorumFixture(id: QuorumLevel, choice?: "ref" | "naive" | "alt") {
  return JSON.parse(
    readFileSync(
      new URL(
        `../../../packages/content/levels/quorum/${id}${choice ? `.${choice}` : ""}.json`,
        import.meta.url,
      ),
      "utf8",
    ),
  );
}
