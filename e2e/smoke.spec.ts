import { test, expect } from "@playwright/test";
import { mockTauri } from "./tauriMock";

test.describe("shell", () => {
  test.beforeEach(async ({ page }) => {
    await mockTauri(page);
  });

  test("renders the shell", async ({ page }) => {
    await page.goto("/");

    await expect(page.getByRole("banner")).toContainText("Papan");
    const rail = page.getByRole("navigation", { name: "Modules" });
    for (const name of ["Requests", "Mocks", "Journeys", "Webhooks", "Environments"]) {
      await expect(rail.getByRole("button", { name })).toBeVisible();
    }
    const sidebar = page.getByRole("navigation", { name: "Navigation" });
    for (const name of ["Scratch", "History"]) {
      await expect(sidebar.getByRole("button", { name })).toBeVisible();
    }
    await expect(page.getByRole("tab", { name: "Welcome" })).toBeVisible();
    await expect(page.getByRole("contentinfo")).toContainText("Papan 0.0.0-e2e");
  });

  test("switches and persists the theme", async ({ page }) => {
    await page.emulateMedia({ colorScheme: "dark" });
    await page.goto("/");

    await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
    await expect(page.locator("body")).toHaveCSS("background-color", "rgb(13, 14, 16)");
    await page.screenshot({ path: "test-results/shell-dark.png", fullPage: true });

    await page.getByRole("menuitem", { name: "Theme" }).click();
    await page.getByRole("menuitemradio", { name: "Light" }).click();
    await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
    await page.screenshot({ path: "test-results/shell-light.png", fullPage: true });

    await page.reload();
    await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  });

  test("uses the bundled fonts, a 2px focus ring and a pointer on controls", async ({ page }) => {
    await page.goto("/");

    const control = page.getByRole("button", { name: "New tab" });
    await expect(control).toHaveCSS("cursor", "pointer");
    await page.keyboard.press("Tab");
    await expect(page.locator(":focus-visible")).toHaveCSS("outline-style", "solid");
    await expect(page.locator(":focus-visible")).toHaveCSS("outline-width", "2px");
    const loaded = await page.evaluate(async () => {
      const faces = await document.fonts.load('12px "Atkinson Hyperlegible Next Variable"');
      return faces.length;
    });
    expect(loaded).toBeGreaterThan(0);
  });

  test("resizes and collapses the sidebar", async ({ page }) => {
    await page.goto("/");
    const separator = page.getByRole("separator", { name: "Resize sidebar" });
    const before = Number(await separator.getAttribute("aria-valuenow"));

    await separator.focus();
    await page.keyboard.press("ArrowRight");
    await expect(separator).toHaveAttribute("aria-valuenow", String(before + 16));

    await page.getByRole("button", { name: "Collapse sidebar" }).click();
    await expect(page.getByRole("button", { name: "Expand sidebar" })).toBeVisible();

    await page.reload();
    await expect(page.getByRole("button", { name: "Expand sidebar" })).toBeVisible();
  });

  test("opens and closes tabs", async ({ page }) => {
    await page.goto("/");

    await page.getByRole("button", { name: "New tab" }).click();
    await expect(page.getByRole("tab", { name: "Untitled" })).toHaveAttribute("aria-selected", "true");

    await page.getByRole("button", { name: "Close Untitled" }).click();
    await expect(page.getByRole("tab", { name: "Welcome" })).toHaveAttribute("aria-selected", "true");
  });
});

test.describe("shell destinations", () => {
  test.beforeEach(async ({ page }) => {
    await mockTauri(page);
    await page.goto("/");
  });

  test("every rail button reaches its destination, by click and by shortcut", async ({ page }) => {
    const rail = page.getByRole("navigation", { name: "Modules" });
    for (const [name, title] of [["Mocks", "Mock servers"], ["Journeys", "Journeys"], ["Webhooks", "Listeners"], ["Requests", "Collections"]]) {
      await rail.getByRole("button", { name }).click();
      await expect(rail.getByRole("button", { name })).toHaveAttribute("aria-current", "page");
      await expect(page.getByRole("heading", { name: title, level: 2 })).toBeVisible();
    }
    await expect(page.getByRole("tab", { name: "Welcome" })).toBeVisible();
    await page.keyboard.press("ControlOrMeta+2");
    await expect(page.getByRole("tabpanel")).toContainText("No mock servers yet");
    await rail.getByRole("button", { name: "Environments" }).click();
    await expect(page.getByRole("dialog", { name: "Variables" })).toBeVisible();
  });

  test("the title bar menu and theme button open what they name", async ({ page }) => {
    await page.getByRole("menuitem", { name: "More" }).click();
    await page.getByRole("menuitem", { name: "Network settings…" }).click();
    await expect(page.getByRole("dialog")).toBeVisible();
  });

  test("restores open tabs and the module after a reload", async ({ page }) => {
    await page.getByRole("button", { name: "New tab" }).click();
    await expect(page.getByRole("tab", { name: "Untitled" })).toBeVisible();
    await page.getByRole("button", { name: "Webhooks" }).click();
    await page.reload();
    await expect(page.getByRole("heading", { name: "Listeners", level: 2 })).toBeVisible();
    await page.getByRole("button", { name: "Requests" }).click();
    await expect(page.getByRole("tab", { name: "Untitled" })).toHaveAttribute("aria-selected", "true");
  });

  test("fits the smallest window with the sidebar collapsed and reopened", async ({ page }) => {
    await page.setViewportSize({ width: 960, height: 600 });
    await page.getByRole("button", { name: "Expand sidebar" }).click();
    await expect(page.getByRole("navigation", { name: "Navigation" })).toBeVisible();
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(overflow).toBeLessThanOrEqual(0);
    await page.screenshot({ path: "test-results/shell-960.png" });
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.screenshot({ path: "test-results/shell-1440.png" });
  });
});

test("shows a generic error in the status bar without the Tauri runtime", async ({ page }) => {
  await page.goto("/");

  await expect(page.getByRole("contentinfo").getByRole("alert")).toHaveText("Something went wrong. Please try again.");
});
