import { expect, test, type Locator, type Page } from "@playwright/test";
import { installMockServerFake } from "./mockServerMock";
import { mockTauri } from "./tauriMock";

const JOURNEY = {
  name: "Checkout",
  settings: { on_failure: "stop" },
  nodes: [
    { id: "n1", type: "start", x: 0, y: 0 },
    { id: "n2", type: "delay", label: "Wait", delay_ms: 500, x: 260, y: 0 },
  ],
  edges: [{ id: "e1", from: "n1", to: "n2" }],
};

async function open(page: Page) {
  await mockTauri(page);
  await installMockServerFake(page);
  await page.goto("/");
}

const rail = (page: Page, name: string) => page.getByRole("navigation", { name: "Modules" }).getByRole("button", { name, exact: true });

async function sendSlow(page: Page) {
  await page.getByRole("button", { name: /^Scratch/ }).click();
  await page.getByRole("button", { name: /Quick check/ }).click();
  await page.getByLabel("URL").fill("http://localhost/slow");
  await page.getByRole("button", { name: "Send", exact: true }).click();
  await expect(page.getByRole("button", { name: "Sending" })).toBeVisible();
}

async function startShop(page: Page) {
  await rail(page, "Mocks").click();
  await page.getByRole("button", { name: /^Shop, / }).click();
  await page.getByRole("button", { name: "Start server" }).click();
  await expect(page.getByRole("button", { name: "Stop server" })).toBeVisible();
}

const hitShop = (page: Page, id: number, path: string) =>
  page.evaluate(
    ({ id, path }) =>
      window.__emit("mock-logged", {
        collection_id: "c1",
        file: "shop",
        entry: { id, at_ms: Date.now(), method: "GET", path, query: "", headers: [], body_text: "", body_truncated: false, remote: "127.0.0.1", route_id: "r1", response_id: "a", status: 200, duration_ms: 4 },
      }),
    { id, path },
  );

async function runHeldJourney(page: Page) {
  await page.evaluate((journey) => {
    const w = window as unknown as { __handlers: Record<string, (a: unknown) => unknown> };
    w.__handlers.save_journey!({ collectionId: "c1", file: "checkout.journey.yaml", journey });
    Object.assign(window, { __journeyScript: { node: "n2", mode: "hold" } });
  }, JOURNEY);
  await rail(page, "Journeys").click();
  await page.getByRole("button", { name: /^Checkout, / }).click();
  await page.getByRole("button", { name: "Run", exact: true }).click();
  await expect(page.locator(".journey-edge-active")).toHaveCount(1);
}

/** Iteration counts of the animations running on an element. */
const iterations = (target: Locator) => target.evaluate((el) => el.getAnimations().map((a) => a.effect!.getTiming().iterations));

const lefts = async (a: Locator, b: Locator) => Math.abs((await a.boundingBox())!.x - (await b.boundingBox())!.x);
const tops = async (a: Locator, b: Locator) => Math.abs((await a.boundingBox())!.y - (await b.boundingBox())!.y);

test.describe("with reduced motion", () => {
  test("nothing animates while sending, serving, capturing or running", async ({ page }) => {
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await page.emulateMedia({ reducedMotion: "reduce" });
    await open(page);
    const still = async () => expect(await page.evaluate(() => document.getAnimations().length)).toBe(0);

    await page.getByRole("treeitem", { name: "Demo API", exact: true }).click();
    await still();
    await sendSlow(page);
    await page.getByRole("tab", { name: /^Headers/ }).click();
    await still();
    await page.getByRole("button", { name: "Cancel" }).click();
    await still();

    await startShop(page);
    await hitShop(page, 50, "/fresh");
    await expect(page.getByRole("button", { name: /\/fresh/ })).toBeVisible();
    await still();

    await rail(page, "Webhooks").click();
    await page.getByRole("tabpanel").getByRole("button", { name: "New listener" }).click();
    await page.getByRole("button", { name: "Start listener" }).click();
    await page.evaluate(() => window.__webhookCapture("w1", { method: "POST", path: "/hooks", body: "{}" }));
    await expect(page.getByRole("region", { name: "Capture detail" })).toBeVisible();
    await still();

    await page.getByRole("menuitem", { name: "Theme" }).click();
    await page.getByRole("menuitemradio", { name: "Dark" }).click();
    await still();

    await runHeldJourney(page);
    await still();
    expect(errors).toEqual([]);
  });
});

test.describe("with motion allowed", () => {
  test.beforeEach(async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "no-preference" });
    await open(page);
  });

  test("a live dot pulses three times and then stays still", async ({ page }) => {
    await startShop(page);
    const dot = page.getByRole("button", { name: /^Shop, / }).locator(".live-dot");
    expect(await iterations(dot)).toEqual([3]);
    await expect.poll(() => iterations(dot), { timeout: 5_000 }).toEqual([]);
    await hitShop(page, 51, "/again");
    await expect.poll(() => iterations(dot)).toEqual([3]);
    await expect(page.getByRole("region", { name: "Live log" }).getByRole("button", { name: /\/again/ })).toHaveClass(/row-new/);
  });

  test("the bar runs only while a request is in flight, and the indicators follow", async ({ page }) => {
    await sendSlow(page);
    // A tab strip that has just appeared places its underline without sliding it in.
    expect(await iterations(page.locator(".tabs-indicator").first())).toEqual([]);
    // The pulse takes the dot's own colour: amber while sending, not the green of a running service.
    const ring = await page.locator(".response-sending .live-dot").evaluate((el) => {
      const [pulse] = el.getAnimations();
      pulse!.pause();
      pulse!.currentTime = 1;
      return getComputedStyle(el).boxShadow;
    });
    // Chromium reports the ring in oklab, where a positive "a" leans red (amber) and green is negative.
    expect(Number(ring.match(/^oklab\([\d.]+ (-?[\d.]+)/)![1])).toBeGreaterThan(0);
    const bar = page.locator(".request-progress-bar");
    expect(await iterations(bar)).toEqual([Infinity]);
    await page.setViewportSize({ width: 960, height: 600 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
    await page.screenshot({ path: "test-results/motion-960-sending.png" });
    await page.getByRole("button", { name: "Cancel" }).click();
    await expect.poll(() => iterations(bar)).toEqual([]);
    await expect(page.locator(".request-progress")).toHaveCSS("opacity", "0");

    const headers = page.getByRole("tab", { name: /^Headers/ });
    await headers.click();
    const underline = page.locator(".tabs", { has: headers }).first().locator(".tabs-indicator").first();
    await expect.poll(() => lefts(underline, headers)).toBeLessThan(1);

    await rail(page, "Webhooks").click();
    await expect.poll(() => tops(page.locator(".rail-indicator"), rail(page, "Webhooks"))).toBeLessThan(1);
    await page.screenshot({ path: "test-results/motion-rail.png" });
  });

  test("journey dashes flow only while the step runs", async ({ page }) => {
    await runHeldJourney(page);
    const edge = page.locator(".journey-edge-active .react-flow__edge-path");
    expect(await iterations(edge)).toEqual([Infinity]);
    await page.getByRole("button", { name: "Stop", exact: true }).click();
    await expect(page.locator(".journey-edge-active")).toHaveCount(0);
  });
});
