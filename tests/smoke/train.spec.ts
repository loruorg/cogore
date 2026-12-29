import { expect, test } from "@playwright/test";

test("Jay writes from random weights, learns words and detects an unstable rate", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto("/train");
  const root = page.locator("[data-train]");
  const start = root.locator("[data-start]");
  const sample = root.locator("[data-sample]");
  const first = await sample.textContent();
  await expect(start).toBeEnabled();
  await expect(root.locator("[data-bird] svg")).toBeVisible();
  await expect(root.locator("[data-value]")).toBeEmpty();
  await expect(root.locator("[data-count]")).toHaveText("Jay knows 0 words");
  await expect(root.locator("[data-guide]")).toHaveAttribute("d", /^M.+L/);
  await expect(root.locator("[data-curve]")).not.toHaveAttribute("d", /L/);
  await expect(root.locator("[name=layers]").first()).toBeHidden();
  await root.locator('[name=width][value="128"]').check();
  await expect(root.locator("[data-stat=steps]")).not.toHaveText("7,443");
  await expect(sample).not.toHaveText(first ?? "");
  await root.locator('[name=width][value="32"]').check();
  await expect(sample).toHaveText(first ?? "");
  await start.click();
  await expect(root.locator("[data-config]")).toBeHidden();
  await expect(start).toHaveText("Pause");
  await expect(sample.locator("strong").first()).toBeVisible({ timeout: 15000 });
  await expect(root.locator("[data-count]")).toHaveText(/Jay knows [1-9]/);
  await expect(root.locator("[data-curve]")).toHaveAttribute("d", /^M.+L/);
  await expect(root.locator("[data-bird]")).toBeInViewport({ ratio: 1 });
  await expect(root.locator("[data-stop]")).toBeInViewport({ ratio: 1 });
  await start.click();
  await expect(start).toHaveText("Resume");
  await start.press("Enter");
  await expect(start).toHaveText("Pause");
  await root.locator("[data-stop]").click();
  await expect(start).toHaveText("Try again");
  await root.locator("[name=rate]").press("End");
  await expect(root.locator("[name=rate]")).toHaveAttribute("aria-valuetext", "0.35");
  await root.locator("[data-more] summary").click();
  await root.locator('[name=warmup][value="0"]').check();
  await start.click();
  await expect(root.locator(".train-stage")).toHaveAttribute("data-outcome", "hot", {
    timeout: 15000,
  });
  await expect(root.locator("[data-share]")).toBeHidden();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  expect(errors).toEqual([]);
});
