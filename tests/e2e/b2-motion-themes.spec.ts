import { expect, test } from "@playwright/test";
import { houseThemes, motion, themeVariables } from "../../packages/ui/src/index";

const durationTokens = [
  ...Object.keys(motion.duration).map((name) => `--dur-${name}`),
  "--stagger-pad",
  "--stagger-probe",
  "--stagger-star",
];

test("the device motion preference sets all first-paint durations without JavaScript", async ({
  browser,
}) => {
  const context = await browser.newContext({ javaScriptEnabled: false, reducedMotion: "reduce" });
  const page = await context.newPage();
  for (const path of ["/", "/map", "/play/signal-01", "/sandbox", "/settings"]) {
    await page.goto(path);
    expect(
      await page.evaluate((tokens) => {
        const style = getComputedStyle(document.documentElement);
        return tokens.map((name) => {
          const value = style.getPropertyValue(name).trim();
          return Number.parseFloat(value) * (value.endsWith("ms") ? 1 : 1000);
        });
      }, durationTokens),
    ).toEqual(durationTokens.map(() => 0));
  }
  await context.close();
});

test("the saved motion setting and device setting use the same state on every board route", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.goto("/settings");
  const reduce = page.getByRole("checkbox", { name: "Reduce motion", exact: true });
  await expect(reduce).toBeEnabled();
  await reduce.check();
  await expect(page.getByText("Settings saved on this device.", { exact: true })).toBeVisible();
  for (const path of ["/", "/map", "/play/signal-01", "/sandbox"]) {
    await page.goto(path);
    await expect(page.locator("html")).toHaveAttribute("data-motion", "reduced");
    expect(
      await page.evaluate((tokens) => {
        const style = getComputedStyle(document.documentElement);
        return tokens.map((name) => {
          const value = style.getPropertyValue(name).trim();
          return Number.parseFloat(value) * (value.endsWith("ms") ? 1 : 1000);
        });
      }, durationTokens),
    ).toEqual(durationTokens.map(() => 0));
  }
  await page.goto("/settings");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await expect(reduce).toBeEnabled();
  await reduce.uncheck();
  await expect(page.getByText("Settings saved on this device.", { exact: true })).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("data-motion", "reduced");
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await expect(page.locator("html")).toHaveAttribute("data-motion", "full");
  expect(
    await page.evaluate(() => {
      const value = getComputedStyle(document.documentElement)
        .getPropertyValue("--dur-base")
        .trim();
      return Number.parseFloat(value) * (value.endsWith("ms") ? 1 : 1000);
    }),
  ).toBe(200);
  await reduce.check();
  await expect(page.locator("html")).toHaveAttribute("data-motion", "reduced");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await expect(page.locator("html")).toHaveAttribute("data-motion", "reduced");
});

test("both house themes use the checked colors and primary hover tones", async ({ page }) => {
  for (const theme of houseThemes) {
    await page.goto("/settings");
    const choice = page.getByRole("button", { name: theme.name, exact: true });
    await expect(choice).toBeEnabled();
    await choice.click();
    await expect(page.getByText("Settings saved on this device.", { exact: true })).toBeVisible();
    await page.goto("/boards");
    await expect(page.locator("html")).toHaveAttribute("data-theme", theme.id);
    const expected = themeVariables(theme);
    expect(
      await page.evaluate((keys) => {
        const style = getComputedStyle(document.documentElement);
        return Object.fromEntries(keys.map((key) => [key, style.getPropertyValue(key).trim()]));
      }, Object.keys(expected)),
    ).toEqual(expected);
    const create = page.getByRole("button", { name: "New board", exact: true });
    await create.hover();
    // Touch screens have no hover. There the fill keeps the primary tone after a tap.
    const hover = await create.evaluate((button) => {
      const probe = document.createElement("span");
      probe.style.background = matchMedia("(hover: hover)").matches
        ? "var(--primary-hover)"
        : "var(--primary)";
      button.append(probe);
      const expected = getComputedStyle(probe).backgroundColor;
      probe.remove();
      return expected;
    });
    // The fill eases to the hover tone, so the check waits for the end of that motion.
    await expect
      .poll(() => create.evaluate((button) => getComputedStyle(button).backgroundColor))
      .toBe(hover);
  }
});

test("vibration defaults on, persists, and stays separate from reduced motion", async ({
  page,
}) => {
  await page.goto("/settings");
  const vibration = page.getByRole("checkbox", { name: "Vibration", exact: true });
  const reduce = page.getByRole("checkbox", { name: "Reduce motion", exact: true });
  await expect(vibration).toBeEnabled();
  await expect(vibration).toBeChecked();
  await vibration.uncheck();
  await expect(page.getByText("Settings saved on this device.", { exact: true })).toBeVisible();
  await page.reload();
  await expect(vibration).toBeEnabled();
  await expect(vibration).not.toBeChecked();
  await reduce.check();
  await expect(page.getByText("Settings saved on this device.", { exact: true })).toBeVisible();
  await expect(vibration).not.toBeChecked();
  await vibration.check();
  await expect(page.getByText("Settings saved on this device.", { exact: true })).toBeVisible();
  await page.reload();
  await expect(vibration).toBeEnabled();
  await expect(vibration).toBeChecked();
  await expect(reduce).toBeChecked();
});
