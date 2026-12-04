import { expect, test, type Page } from "@playwright/test";
import { installMockServerFake } from "./mockServerMock";
import { mockTauri } from "./tauriMock";

const noOverflow = async (page: Page) =>
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);

async function openModule(page: Page, theme: string, empty = false) {
  await mockTauri(page);
  await installMockServerFake(page, { empty });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Theme" }).click();
  await page.getByRole("menuitemradio", { name: theme }).click();
  await page.getByRole("button", { name: "Mocks", exact: true }).click();
}

const server = (page: Page, name: string) => page.getByRole("button", { name: new RegExp(`^${name}, `) });

for (const theme of ["Light", "Dark"] as const) {
  test.describe(`Mocks, ${theme}`, () => {
    let errors: string[] = [];

    test.beforeEach(({ page }) => {
      errors = [];
      page.on("pageerror", (error) => errors.push(error.message));
      page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
    });

    test.afterEach(() => expect(errors).toEqual([]));

    const shot = (page: Page, name: string) =>
      page.screenshot({ path: `test-results/mocks-${theme.toLowerCase()}-${name}.png` });

    test("starts a server, shows its hits and fits the smallest window", async ({ page }) => {
      await openModule(page, theme);
      await server(page, "Shop").click();
      await page.getByRole("button", { name: "Start server" }).click();
      await expect(page.getByRole("button", { name: "Stop server" })).toBeVisible();
      await expect(page.getByText("127.0.0.1:3000 · running")).toBeVisible();
      await expect(page.getByRole("region", { name: "Live log" }).getByRole("button")).toHaveCount(3);
      await page.getByRole("button", { name: /^Response 2,/ }).click();
      await expect(page.getByLabel("Response 2 status")).toHaveValue("404");
      await expect(page.getByRole("region", { name: "Live log" })).toBeInViewport({ ratio: 1 });
      expect((await page.locator(".mock-server-line").first().boundingBox())?.height).toBeLessThan(22);
      await noOverflow(page);
      await shot(page, "running");

      await page.setViewportSize({ width: 960, height: 600 });
      await noOverflow(page);
      await expect(page.getByRole("button", { name: "Stop server" })).toBeInViewport({ ratio: 1 });
      await expect(page.getByRole("region", { name: "Live log" })).toBeInViewport({ ratio: 1 });
      await shot(page, "960");

      await page.getByRole("button", { name: "Expand sidebar" }).click();
      await noOverflow(page);
      expect((await page.locator(".mock-http").boundingBox())?.height).toBeGreaterThanOrEqual(230);
      await shot(page, "960-sidebar");
      await page.getByRole("button", { name: "Logs" }).click();
      await expect(page.getByRole("list", { name: "Requests" }).getByRole("button").first()).toHaveCSS("border-top-width", "0px");
    });

    test("shows starting and a taken port", async ({ page }) => {
      await openModule(page, theme);
      await server(page, "Slow").click();
      await page.getByRole("button", { name: "Start server" }).click();
      await expect(page.getByRole("button", { name: "Starting", exact: true })).toBeDisabled();
      await shot(page, "starting");

      await server(page, "Taken").click();
      await page.getByRole("switch", { name: "Run Taken" }).click();
      await expect(page.getByRole("alert").filter({ hasText: "Port 3001 is already in use" })).toHaveCount(1);
      await shot(page, "port-in-use");
      await page.getByRole("button", { name: "Change port" }).click();
      await expect(page.getByLabel("Port", { exact: true })).toBeFocused();
      await shot(page, "settings");
    });

    test("starts from no servers", async ({ page }) => {
      await openModule(page, theme, true);
      await expect(page.getByRole("heading", { name: "No mock servers yet" })).toBeVisible();
      await shot(page, "empty");
      await page.getByRole("button", { name: "New mock server" }).click();
      await expect(page.getByRole("heading", { name: "No routes yet" })).toBeVisible();
      await shot(page, "no-routes");
    });
  });
}
