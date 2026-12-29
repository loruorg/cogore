import { randomUUID } from "node:crypto";
import { createRequire } from "node:module";
import { expect, test } from "@playwright/test";
import { type BoardSnapshot, BoardSnapshotSchema } from "../../packages/schema/src/index";
import { finishEmailSignIn, startEmail } from "./support/auth";
import { importQuorumDesign } from "./support/c-quorum";
import { closeCoreReport, openCoreLevel, submitCoreLevel } from "./support/core-levels";
import { newestRunUpload } from "./support/d-account";

const { parse } = createRequire(new URL("../../packages/schema/package.json", import.meta.url))(
  "valibot",
);

for (const id of ["quorum-04", "quorum-28"] as const) {
  test(`the real API verifies ${id} peer links and fixed fault settings`, async ({ page }) => {
    test.setTimeout(120_000);
    await page.goto("/settings");
    const signIn = await startEmail(page, `raft-${randomUUID()}@example.test`);
    await finishEmailSignIn(page, signIn.code);
    await expect(signIn.sheet).not.toBeVisible();
    await openCoreLevel(page, id);
    for (const [choice, pass] of [
      ["ref", true],
      ["naive", false],
      ["alt", true],
    ] as const) {
      // An imported design that passes can record a scored run by itself.
      let board: BoardSnapshot | undefined;
      const response = await newestRunUpload(page, id, async () => {
        board = await importQuorumDesign(page, id, choice);
        await submitCoreLevel(page, pass);
      });
      expect(response.status()).toBe(201);
      const result = await response.json();
      expect(result.verified).toBe(true);
      expect(result.report.pass).toBe(pass);
      const request = response.request().postDataJSON();
      expect(request.answer).toBeNull();
      expect(request.checkpoints).toEqual([]);
      expect(request).not.toHaveProperty("lab");
      expect(request.board.connections).toEqual(
        (parse(BoardSnapshotSchema, board) as BoardSnapshot).connections,
      );
      if (pass) {
        expect(result.report.correctness.lostWrites).toBe(0);
        expect(result.report.correctness.splitBrainWrites).toBe(0);
        expect(
          result.report.targets.find((target: { metric: string }) => target.metric === "rto")
            .measured,
        ).toBeLessThanOrEqual(0.6);
        await expect(page.getByRole("status", { name: "Progress sync" })).toHaveText(
          "Progress synced.",
        );
      }
      if (id === "quorum-28") {
        const waves = result.report.limits.find(
          (limit: { textKey: string }) => limit.textKey === "sim.limit.surviveSlo",
        );
        expect(waves).toBeTruthy();
        expect(waves.pass).toBe(pass);
        if (pass) expect(waves.measured).toBeGreaterThanOrEqual(0.9);
        else expect(waves.measured).toBeLessThan(0.9);
      }
      if (choice === "ref") expect(result.report.stars).toBe(3);
      await closeCoreReport(page);
    }
  });
}
