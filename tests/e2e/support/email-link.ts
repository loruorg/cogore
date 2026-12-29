import { expect } from "@playwright/test";

export async function emailLink(email: string) {
  const mail = process.env.TEST_MAILPIT_URL ?? "http://127.0.0.1:8025";
  let link = "";
  await expect
    .poll(
      async () => {
        const response = await fetch(`${mail}/api/v1/messages?limit=100`);
        if (!response.ok) throw new Error("The local mailbox is unavailable.");
        const data = (await response.json()) as {
          messages: Array<{ ID: string; To: Array<{ Address: string }> }>;
        };
        const message = data.messages.find((message) =>
          message.To.some((to) => to.Address === email),
        );
        if (!message) return false;
        const detail = await fetch(`${mail}/api/v1/message/${message.ID}`);
        if (!detail.ok) throw new Error("The local message is unavailable.");
        const body = (await detail.json()) as { Text: string };
        link = body.Text.match(/http:\/\/localhost:\d+\/signin\/link#t=[A-Za-z0-9_-]+/)?.[0] ?? "";
        if (
          link &&
          new URL(link).origin !==
            new URL(process.env.TEST_SITE_URL ?? "http://localhost:4342").origin
        )
          throw new Error("The sign-in link does not belong to the local test site.");
        return Boolean(link);
      },
      { timeout: 15_000 },
    )
    .toBe(true);
  return link;
}
