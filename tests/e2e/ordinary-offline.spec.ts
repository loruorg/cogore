import { test } from "@playwright/test";
import { importQuorumDesign } from "./support/c-quorum";
import { checkCoreOffline } from "./support/core-offline";
import { tailLevel } from "./support/scale-tail";

for (const id of ["quorum-04", "quorum-28"] as const) {
  test(`${id} keeps a safe peer board offline`, { tag: "@fixed-origin" }, async ({
    context,
    browserName,
  }) => {
    test.setTimeout(120_000);
    await checkCoreOffline(context, browserName, id, async (offline) => {
      await importQuorumDesign(offline, id, "ref");
    });
  });
}
test("Scale tail keeps the exact answer offline", { tag: "@fixed-origin" }, async ({
  context,
  browserName,
}) => {
  test.setTimeout(90_000);
  await checkCoreOffline(context, browserName, tailLevel.id, async (offline) => {
    await offline
      .getByRole("spinbutton", { name: `Your estimate (${tailLevel.estimate.unit})`, exact: true })
      .fill(String(tailLevel.estimate.answer));
  });
});
