import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { expect } from "@playwright/test";

const exec = promisify(execFile);

export async function recoveryCancelLink(email: string, after: number) {
  let link = "";
  const origin = process.env.TEST_MAILPIT_URL ?? "http://127.0.0.1:8025";
  await expect
    .poll(
      async () => {
        const list = await fetch(`${origin}/api/v1/messages?limit=100`);
        if (!list.ok) throw new Error("The test mailbox is unavailable.");
        const data = (await list.json()) as {
          messages: Array<{
            ID: string;
            Subject: string;
            Created: string;
            To: Array<{ Address: string }>;
          }>;
        };
        const notice = data.messages.find(
          (message) =>
            message.Subject === "Cogore: Account recovery started" &&
            Date.parse(message.Created) >= after - 1000 &&
            message.To.some((to) => to.Address === email),
        );
        if (!notice) return false;
        const response = await fetch(`${origin}/api/v1/message/${notice.ID}`);
        const message = (await response.json()) as { Text: string };
        link =
          message.Text.match(/http:\/\/localhost:\d+\/settings\?recoveryCancel=[\w-]+/)?.[0] ?? "";
        if (
          link &&
          new URL(link).origin !==
            new URL(process.env.TEST_SITE_URL ?? "http://localhost:4342").origin
        )
          throw new Error("The recovery link does not belong to the local test site.");
        return !!link;
      },
      { timeout: 15_000 },
    )
    .toBe(true);
  return link;
}

// Change one test account's stored deadline after its real 72-hour guard has been tested.
// This does not expose a clock-control route or change the application clock.
export async function makeRecoveryReady(email: string) {
  if (!/^recover-[a-f0-9-]{36}@example\.test$/.test(email))
    throw new Error("A recovery test email is required.");
  const target = new URL(
    process.env.TEST_DATABASE_URL ??
      "postgres://cogore:local-development-only@127.0.0.1:55432/cogore",
  );
  if (
    !["127.0.0.1", "localhost"].includes(target.hostname) ||
    !/^[1-9][0-9]{0,4}$/.test(target.port) ||
    Number(target.port) > 65535 ||
    target.username !== "cogore" ||
    target.pathname !== "/cogore"
  )
    throw new Error("The deadline helper only uses the local E2E database.");
  let id = process.env.TEST_POSTGRES_CONTAINER;
  if (!id) {
    const { stdout } = await exec(
      "docker",
      [
        "ps",
        "--filter",
        "label=com.docker.compose.service=postgres",
        "--format",
        "{{.ID}}\t{{.Ports}}",
      ],
      { timeout: 15_000 },
    );
    const line = stdout.split("\n").find((line) => line.includes(`127.0.0.1:${target.port}->5432`));
    id = line?.split("\t")[0];
  }
  if (!id || !/^[a-zA-Z0-9][a-zA-Z0-9_.-]{0,127}$/.test(id))
    throw new Error("The local E2E database container was not found.");
  // A host-network container (where bridge ports are blocked) listens on the URL port itself.
  const mode = (
    await exec("docker", ["inspect", "--format", "{{.HostConfig.NetworkMode}}", id], {
      timeout: 15_000,
    })
  ).stdout.trim();
  const hostNetwork = mode === "host";
  if (!hostNetwork) {
    const inspected = await exec(
      "docker",
      ["inspect", "--format", "{{json .NetworkSettings.Ports}}", id],
      { timeout: 15_000 },
    );
    const bindings = JSON.parse(inspected.stdout) as Record<
      string,
      { HostIp: string; HostPort: string }[]
    >;
    if (
      !bindings["5432/tcp"]?.some(
        (binding) => binding.HostIp === "127.0.0.1" && binding.HostPort === target.port,
      )
    )
      throw new Error("The database container does not match the local E2E URL.");
  }
  const query = `UPDATE account_recovery r SET eligible_at=NOW()-INTERVAL '1 second' FROM users u WHERE r.user_id=u.id AND u.email='${email}' AND r.completed_at IS NULL AND r.cancelled_at IS NULL RETURNING r.id;`;
  const changed = await exec(
    "docker",
    [
      "exec",
      ...(hostNetwork ? ["-e", `PGPASSWORD=${decodeURIComponent(target.password)}`] : []),
      id,
      "psql",
      "-U",
      "cogore",
      "-d",
      "cogore",
      ...(hostNetwork ? ["-h", "127.0.0.1", "-p", target.port] : []),
      "-v",
      "ON_ERROR_STOP=1",
      "-c",
      query,
    ],
    { timeout: 15_000 },
  );
  if (!changed.stdout.includes("UPDATE 1"))
    throw new Error("Exactly one recovery request must change.");
}
