import { expect, test, type Page } from "@playwright/test";
import { mockTauri } from "./tauriMock";

const noOverflow = async (page: Page) =>
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);

const BODY = JSON.stringify({ id: "evt_3QbK2fLk", type: "payment_intent.succeeded", data: { amount: 4200, currency: "usd" } });

for (const theme of ["Light", "Dark"] as const) {
  test.describe(`Webhooks, ${theme}`, () => {
    let errors: string[] = [];

    test.beforeEach(async ({ page }) => {
      errors = [];
      page.on("pageerror", (error) => errors.push(error.message));
      page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
      await mockTauri(page);
      await page.goto("/");
      await page.getByRole("menuitem", { name: "Theme" }).click();
      await page.getByRole("menuitemradio", { name: theme }).click();
      await page.getByRole("button", { name: "Webhooks", exact: true }).click();
    });

    test.afterEach(() => expect(errors).toEqual([]));

    const shot = (page: Page, name: string) =>
      page.screenshot({ path: `test-results/webhooks-${theme.toLowerCase()}-${name}.png` });

    test("goes from no listeners to a capture, down to the smallest window", async ({ page }) => {
      await expect(page.getByRole("heading", { name: "No listeners yet" })).toBeVisible();
      await shot(page, "empty");
      const add = await page.getByRole("navigation", { name: "Navigation" }).getByRole("button", { name: "New listener" }).boundingBox();
      const title = await page.getByRole("heading", { name: "Listeners", exact: true }).boundingBox();
      expect(Math.abs(add!.y + add!.height / 2 - (title!.y + title!.height - 20))).toBeLessThanOrEqual(8);
      await page.getByRole("tabpanel").getByRole("button", { name: "New listener" }).click();
      await shot(page, "stopped");
      await page.getByRole("button", { name: "Start listener" }).click();
      await expect(page.getByRole("heading", { name: "Waiting for the first request" })).toBeVisible();
      await shot(page, "waiting");

      await page.evaluate((body) => {
        window.__webhookCapture("w1", { method: "POST", path: "/hooks", body });
      }, BODY);
      await expect(page.getByRole("region", { name: "Capture detail" })).toBeVisible();
      await page.evaluate(() => window.__webhookCapture("w1", { method: "DELETE", path: "/hooks/customers/1", body: "{}" }));
      await expect(page.getByText("new", { exact: true })).toBeVisible();
      await noOverflow(page);
      await shot(page, "captures");

      await page.setViewportSize({ width: 960, height: 600 });
      const replay = page.getByRole("button", { name: "Replay as new request" });
      await expect(replay).toBeInViewport({ ratio: 1 });
      await noOverflow(page);
      await shot(page, "960");
      await page.getByRole("button", { name: "Expand sidebar" }).click();
      await expect(replay).toBeInViewport({ ratio: 1 });
      await expect(page.locator(".capture-code")).toBeInViewport({ ratio: 0.95 });
      expect((await page.locator(".capture-code").boundingBox())?.height).toBeGreaterThanOrEqual(100);
      await noOverflow(page);
      await shot(page, "960-sidebar");
    });

    test("explains a taken port", async ({ page }) => {
      await page.evaluate(() => {
        const w = window as unknown as { __handlers: Record<string, unknown> };
        w.__handlers.start_webhook = () =>
          Promise.reject({ code: "invalid_input", message: "Port 4040 is already in use. Choose another port, or 0 for any free port." });
      });
      await page.getByRole("tabpanel").getByRole("button", { name: "New listener" }).click();
      await page.getByRole("button", { name: "Start listener" }).click();
      await expect(page.getByRole("alert")).toHaveCount(1);
      await shot(page, "port-in-use");
      await page.getByRole("button", { name: "Change port" }).click();
      await expect(page.getByLabel("Port (0 for any free port)")).toBeFocused();
      await shot(page, "settings");
    });
  });
}
