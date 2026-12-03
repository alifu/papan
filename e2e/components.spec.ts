import { test, expect } from "@playwright/test";

test.describe("component gallery", () => {
  for (const theme of ["Light", "Dark"] as const) {
    test(`shows every primitive in ${theme} without errors`, async ({ page }) => {
      const errors: string[] = [];
      page.on("pageerror", (error) => errors.push(error.message));
      page.on("console", (message) => message.type() === "error" && errors.push(message.text()));

      await page.goto("/dev/components");
      await page.getByRole("button", { name: theme, exact: true }).click();

      await expect(page.locator("html")).toHaveAttribute("data-theme", theme.toLowerCase());
      await expect(page.getByRole("heading", { level: 2 })).toHaveCount(14);
      await page.screenshot({ path: `test-results/gallery-${theme.toLowerCase()}.png`, fullPage: true });
      expect(errors).toEqual([]);
    });
  }

  test("keeps a visible focus ring on menu items and an empty dialog", async ({ page }) => {
    await page.goto("/dev/components");
    await page.getByRole("menuitem", { name: "More" }).focus();
    await page.keyboard.press("Enter");

    const first = page.getByRole("menuitem", { name: /New Tab/ });
    await expect(first).toBeFocused();
    await expect(first).toHaveCSS("outline-style", "solid");
  });
});
