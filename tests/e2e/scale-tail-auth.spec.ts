import { randomUUID } from "node:crypto";
import { expect, test } from "@playwright/test";
import { finishEmailSignIn, startEmail } from "./support/auth";
import { closeCoreReport, openCoreLevel, submitCoreLevel } from "./support/core-levels";
import { tailEstimates, tailLevel } from "./support/scale-tail";

test("the real API verifies tail probability and rejects missing or wrong-unit answers", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  await page.goto("/settings");
  const signIn = await startEmail(page, `tail-${randomUUID()}@example.test`);
  await finishEmailSignIn(page, signIn.code);
  await expect(signIn.sheet).not.toBeVisible();
  await openCoreLevel(page, tailLevel.id);
  let valid: Record<string, unknown> | undefined;
  for (const [value, stars] of tailEstimates()) {
    await page
      .getByRole("spinbutton", { name: `Your estimate (${tailLevel.estimate.unit})`, exact: true })
      .fill(String(value));
    const uploaded = page.waitForResponse(
      (response) =>
        response.url().endsWith("/v1/runs") &&
        response.request().method() === "POST" &&
        response.request().postDataJSON()?.levelRef === tailLevel.id,
    );
    await submitCoreLevel(page, stars > 0);
    const response = await uploaded;
    expect(response.status()).toBe(201);
    const result = await response.json();
    expect(result.verified).toBe(true);
    expect(result.report.pass).toBe(stars > 0);
    expect(result.report.stars).toBe(stars);
    valid = response.request().postDataJSON();
    expect(valid?.answer).toEqual({ type: "estimate", value, unit: "percent" });
    await closeCoreReport(page);
  }
  if (!valid) throw new Error("The real estimate submission is missing.");
  for (const answer of [
    null,
    { type: "estimate", value: tailLevel.estimate.answer, unit: "probability" },
  ]) {
    const response = await context.request.post("http://localhost:8081/v1/runs", {
      headers: {
        Origin: new URL(page.url()).origin,
        "X-Cogore-CSRF": "1",
        "Idempotency-Key": randomUUID(),
      },
      data: { ...valid, answer },
    });
    expect(response.status()).toBe(409);
    const result = await response.json();
    expect(result.code).toBe("run.verify_mismatch");
  }
});
