import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { runWorkQueueAccount, workQueueProfiles } from "../tests/e2e/work-queue-account.mjs";
import {
  verifyWorkQueueV2Content,
  workQueueV2AccountBatches,
} from "../tests/e2e/work-queue-v2-account.mjs";
import { queueProject } from "./e2e-batches.mjs";
import { queueGatePreflight } from "./e2e-specialized.mjs";
import { runWorkQueueE2E, workQueueE2EOptions } from "./work-queue-e2e.mjs";

export function workQueueV2BrowserBatches() {
  return workQueueProfiles.flatMap((project) => [
    {
      project,
      group: "v2-editor",
      grep: "V2 ",
      expected: 18,
      emailStarts: 0,
      fixture: null,
      testFile: "work-queue-v2.spec.ts",
    },
    ...workQueueV2AccountBatches().filter((batch) => batch.project === project),
  ]);
}

export async function runWorkQueueV2E2E(env = process.env, dependencies = {}, project) {
  await queueGatePreflight({ v2: true, history: false, focused: true }, env);
  const metadata = JSON.parse(await readFile(env.WORK_QUEUE_V2_RUN_INPUTS, "utf8"));
  const contentDirectory = await verifyWorkQueueV2Content(metadata);
  const options = workQueueE2EOptions({
    ...env,
    WORK_QUEUE_E2E_METADATA: env.WORK_QUEUE_V2_RUN_INPUTS,
  });
  return (dependencies.run ?? runWorkQueueE2E)(options, {
    ...dependencies,
    runAccount: (accountOptions, accountDependencies) =>
      (dependencies.runAccount ?? runWorkQueueAccount)(
        {
          ...accountOptions,
          project,
          contentDirectory,
          batches: workQueueV2BrowserBatches(),
        },
        accountDependencies,
      ),
  });
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const result = await runWorkQueueV2E2E(process.env, {}, queueProject(process.argv.slice(2)));
    console.log(JSON.stringify({ folder: result.folder, exit: result.exit, error: result.error }));
    process.exitCode = result.exit;
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  }
}
