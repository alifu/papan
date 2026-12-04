import { expect, test, type Page } from "@playwright/test";
import { mockTauri } from "./tauriMock";

const noOverflow = async (page: Page) =>
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);

const JOURNEY = {
  name: "Checkout happy path",
  settings: { on_failure: "stop" },
  nodes: [
    { id: "n1", type: "start", x: 0, y: 0 },
    { id: "n2", type: "request", label: "Login", request: "auth/login.http.yaml", x: 260, y: 0 },
    { id: "n3", type: "assert", label: "Order created", check: { source: "status", op: "eq", value: "201" }, x: 260, y: 180 },
    { id: "n4", type: "delay", label: "Settle", delay_ms: 500, x: 520, y: 180 },
  ],
  edges: [
    { id: "e1", from: "n1", to: "n2" },
    { id: "e2", from: "n2", to: "n3", map: [{ name: "token", source: "body", path: "accessToken" }] },
    { id: "e3", from: "n3", to: "n4" },
  ],
};

type Script = { node: string; mode: "hold" | "fail" } | null;
const script = (page: Page, value: Script) =>
  page.evaluate((v) => void Object.assign(window, { __journeyScript: v ?? undefined }), value);

async function openSeeded(page: Page) {
  await page.evaluate((journey) => {
    const w = window as unknown as { __handlers: Record<string, (a: unknown) => unknown> };
    w.__handlers.save_journey!({ collectionId: "c1", file: "checkout.journey.yaml", journey });
  }, JOURNEY);
  await page.getByRole("button", { name: "Journeys", exact: true }).click();
  await page.getByRole("button", { name: /^Checkout happy path, / }).click();
  await expect(page.getByLabel("Journey canvas").locator(".react-flow__node")).toHaveCount(4);
}

for (const theme of ["Light", "Dark"] as const) {
  test.describe(`Journeys, ${theme}`, () => {
    let errors: string[] = [];

    test.beforeEach(async ({ page }) => {
      errors = [];
      page.on("pageerror", (error) => errors.push(error.message));
      page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
      await mockTauri(page);
      await page.goto("/");
      await page.getByRole("menuitem", { name: "Theme" }).click();
      await page.getByRole("menuitemradio", { name: theme }).click();
    });

    test.afterEach(() => expect(errors).toEqual([]));

    const shot = (page: Page, name: string) => page.screenshot({ path: `test-results/journeys-${theme.toLowerCase()}-${name}.png` });

    test("starts empty and makes the first journey", async ({ page }) => {
      await page.getByRole("button", { name: "Journeys", exact: true }).click();
      await expect(page.getByRole("heading", { name: "No journeys yet" })).toBeVisible();
      await shot(page, "empty");
      await page.getByRole("tabpanel").getByRole("button", { name: "New journey", exact: true }).click();
      await expect(page.getByLabel("Journey canvas")).toBeVisible();
    });

    test("edits, runs, and shows a failed step", async ({ page }) => {
      await openSeeded(page);
      await page.getByLabel("Journey canvas").locator(".react-flow__node", { hasText: "Login" }).click();
      await noOverflow(page);
      await shot(page, "edit");

      await script(page, { node: "n3", mode: "hold" });
      const header = page.locator(".journey-head");
      const idle = (await header.boundingBox())!.height;
      await page.getByRole("button", { name: "Run", exact: true }).click();
      await expect(page.getByRole("heading", { name: "Running" })).toBeVisible();
      await expect(page.getByText("Running 1/3")).toBeVisible();
      await expect(page.getByRole("button", { name: "Journey · Checkout happy path running" })).toBeVisible();
      expect((await header.boundingBox())!.height).toBe(idle);
      await shot(page, "running");
      await page.getByRole("button", { name: "Stop", exact: true }).click();
      await expect(page.getByRole("heading", { name: "Cancelled" })).toBeVisible();

      await script(page, { node: "n3", mode: "fail" });
      await page.getByRole("button", { name: "Run", exact: true }).click();
      await expect(page.getByRole("heading", { name: "Failed at step 2" })).toBeVisible();
      const check = page.getByRole("group", { name: "Failed assertion" });
      await expect(check).toContainText("received 500");
      await expect(page.getByRole("button", { name: /^Checkout happy path, 3 steps · failed at step 2/ })).toBeVisible();
      await noOverflow(page);
      await shot(page, "failed");

      await page.setViewportSize({ width: 960, height: 600 });
      const run = page.getByRole("button", { name: "Run", exact: true });
      await expect(run).toBeInViewport({ ratio: 1 });
      await expect(page.getByRole("heading", { name: "Failed at step 2" })).toBeInViewport({ ratio: 1 });
      expect((await page.getByLabel("Journey canvas").boundingBox())!.height).toBeGreaterThanOrEqual(240);
      await noOverflow(page);
      await shot(page, "960");
      await page.getByRole("menuitem", { name: "Add node" }).click();
      await expect(page.getByRole("menu", { name: "Add node" })).toBeInViewport({ ratio: 1 });
      await page.keyboard.press("Escape");
      await page.getByRole("button", { name: "Expand sidebar" }).click();
      await expect(run).toBeInViewport({ ratio: 1 });
      expect((await page.getByLabel("Journey canvas").boundingBox())!.height).toBeGreaterThanOrEqual(180);
      await noOverflow(page);
      await shot(page, "960-sidebar");
    });
  });
}
