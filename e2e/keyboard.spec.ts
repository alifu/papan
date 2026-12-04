import { expect, test, type Page } from "@playwright/test";
import { installMockServerFake } from "./mockServerMock";
import { mockTauri } from "./tauriMock";

const rail = (page: Page, name: string) => page.getByRole("navigation", { name: "Modules" }).getByRole("button", { name, exact: true });

const JOURNEY = {
  name: "Checkout",
  settings: { on_failure: "stop" },
  nodes: [
    { id: "n1", type: "start", x: 0, y: 0 },
    { id: "n2", type: "delay", label: "Wait", delay_ms: 500, x: 260, y: 0 },
    { id: "n3", type: "end", x: 520, y: 0 },
  ],
  edges: [{ id: "e1", from: "n1", to: "n2" }],
};

test.beforeEach(async ({ page }) => {
  await mockTauri(page);
  await installMockServerFake(page);
  await page.goto("/");
});

test("journey nodes and edges show focus and open their settings from the keyboard", async ({ page }) => {
  await page.evaluate((journey) => {
    const w = window as unknown as { __handlers: Record<string, (a: unknown) => unknown> };
    w.__handlers.save_journey!({ collectionId: "c1", file: "checkout.journey.yaml", journey });
  }, JOURNEY);
  await rail(page, "Journeys").click();
  await page.getByRole("button", { name: /^Checkout, / }).click();
  const node = page.locator(".react-flow__node", { hasText: "Wait" });
  await page.getByRole("button", { name: "Tidy up" }).focus();
  for (let i = 0; i < 20 && !(await node.evaluate((el) => el === document.activeElement)); i += 1) await page.keyboard.press("Tab");
  await expect(node).toBeFocused();
  await expect(node).toHaveCSS("outline-style", "solid");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("region", { name: "Node settings" })).toBeVisible();

  await page.getByRole("menuitem", { name: "Connect to" }).focus();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await expect(page.locator(".react-flow__edge")).toHaveCount(2);

  const edge = page.locator(".react-flow__edge").first();
  await edge.focus();
  await expect(edge.locator(".react-flow__edge-path")).toHaveCSS("stroke-width", "3px");
});

test("arrow keys move through the sidebar lists", async ({ page }) => {
  await rail(page, "Mocks").click();
  const server = (name: string) => page.getByRole("button", { name: new RegExp(`^${name}, `) });
  await server("Shop").focus();
  await page.keyboard.press("ArrowDown");
  await expect(server("Taken")).toBeFocused();
  await page.keyboard.press("ArrowUp");
  await expect(server("Shop")).toBeFocused();

  await rail(page, "Webhooks").click();
  await page.getByRole("tabpanel").getByRole("button", { name: "New listener" }).click();
  await page.getByRole("button", { name: "Start listener" }).click();
  await page.evaluate(() => {
    window.__webhookCapture("w1", { method: "POST", path: "/first", body: "{}" });
    window.__webhookCapture("w1", { method: "POST", path: "/second", body: "{}" });
  });
  const capture = (path: string) => page.getByRole("list", { name: "Captured requests" }).getByRole("button", { name: new RegExp(path) });
  await capture("/second").focus();
  await page.keyboard.press("ArrowDown");
  await expect(capture("/first")).toBeFocused();
});
