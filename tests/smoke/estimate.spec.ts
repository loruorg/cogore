import { expect, type Page, test } from "@playwright/test";

const field = (page: Page) => page.getByRole("textbox", { name: /Estimate in/ });
const check = (page: Page) => page.getByRole("button", { name: "Check estimate" });
const day = "2027-01-04";

async function countAnswers(page: Page) {
  return page.evaluate(async (day) => {
    const rows = await new Promise<{ kind: string; value: { question?: string } }[]>(
      (resolve, reject) => {
        const open = indexedDB.open("cogore-study");
        open.onerror = () => reject(open.error);
        open.onsuccess = () => {
          const db = open.result;
          const request = db.transaction("rows").objectStore("rows").getAll();
          request.onerror = () => reject(request.error);
          request.onsuccess = () => resolve(request.result);
          db.close();
        };
      },
    );
    return rows.filter((row) => row.kind === "answer" && row.value.question === `estimate-${day}`)
      .length;
  }, day);
}

test("a guest can resume, calculate, share without the answer and earn XP once", async ({
  page,
}) => {
  await page.clock.setFixedTime(new Date(`${day}T21:00:00Z`));
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "share", {
      value: async ({ text }: { text: string }) => {
        document.body.dataset.shared = text;
      },
    });
  });
  await page.goto("/estimate");
  await expect(field(page)).toBeEditable();
  await expect(page.getByText(/How long does it take to copy one checkpoint/)).toBeVisible();
  await field(page).fill("1/0");
  await field(page).press("Enter");
  await expect(field(page)).toHaveAttribute("aria-invalid", "true");
  await field(page).fill("8");
  await field(page).press("Enter");
  await expect(page.getByText("Too low", { exact: true })).toBeVisible();
  await expect(page.getByText("within 5×")).toBeVisible();
  await page.reload();
  await expect(page.getByText("Try 2 of 4")).toBeVisible();
  await page.getByRole("button", { name: /Checkpoint.*320 GB/ }).click();
  await expect(field(page)).toHaveValue("320");
  await field(page).fill("320 * 8 / 80");
  await expect(page.getByText("Reads as 32 s")).toBeVisible();
  await check(page).click();
  await expect(page.getByRole("heading", { name: /Bullseye.*32 s/ })).toBeVisible();
  await expect(
    page.getByRole("link", { name: /Lesson/ }).filter({ hasText: "Checkpoint storage" }),
  ).toHaveAttribute("href", "/lessons/checkpoint-storage");
  await page.getByRole("button", { name: "Share result" }).click();
  const text = await page.locator("body").getAttribute("data-shared");
  expect(text).toContain("Too low (within 5×) / Bullseye");
  expect(text).toContain(`https://cogore.com/estimate?day=${day}`);
  expect(text).not.toMatch(/32|320|\p{Extended_Pictographic}/u);
  await page.reload();
  await expect(page.getByText("How to calculate it")).toBeVisible();
  await expect(field(page)).toHaveCount(0);
  expect(await countAnswers(page)).toBe(1);
});

test("practice allows four tries and shows no answer in the preview", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2027-01-05T00:01:00Z"));
  await page.goto(`/estimate?day=${day}`);
  await expect(page.getByText("Practice", { exact: true }).first()).toBeVisible();
  await expect(field(page)).toBeEditable();
  await expect(page.locator('link[rel="canonical"]')).toHaveAttribute(
    "href",
    "https://cogore.com/estimate",
  );
  for (const content of await page
    .locator('meta[property^="og:"],meta[name^="twitter:"]')
    .evaluateAll((nodes) => nodes.map((node) => node.getAttribute("content"))))
    expect(content).not.toContain("32 s");
  for (const guess of ["3k", "1", "90", "200"]) {
    await expect(field(page)).toBeEditable();
    await field(page).fill(guess);
    await check(page).click();
    await expect(page.getByText("Too high", { exact: true }).first()).toBeVisible();
  }
  await expect(page.getByRole("heading", { name: /Four tries used.*32 s/ })).toBeVisible();
  expect(await countAnswers(page)).toBe(0);
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    ),
  ).toBe(0);
  await page.locator(".est-date").getByRole("link", { name: "Today" }).click();
  await expect(field(page)).toBeEditable();
  await expect(page.getByText("Try 1 of 4")).toBeVisible();
});
