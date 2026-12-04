import { expect, test, type Page } from "@playwright/test";
import { installGrpcFake } from "./grpcMock";
import { mockTauri } from "./tauriMock";

const noOverflow = async (page: Page) =>
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);

async function openScratch(page: Page) {
  await page.getByRole("button", { name: /^Scratch/ }).click();
  await page.getByRole("button", { name: /Quick check/ }).click();
}

async function send(page: Page, path: string) {
  await page.getByLabel("URL").fill(`http://localhost${path}`);
  await page.getByRole("button", { name: "Send", exact: true }).click();
}

for (const theme of ["Light", "Dark"] as const) {
  test.describe(`API client, ${theme}`, () => {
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

    const shot = (page: Page, name: string) =>
      page.screenshot({ path: `test-results/api-${theme.toLowerCase()}-${name}.png` });

    test("shows a response beside the request, then stacked in a narrow window", async ({ page }) => {
      await page.getByRole("treeitem", { name: "Demo API", exact: true }).click();
      await openScratch(page);
      await send(page, "/json?a=1");
      await expect(page.getByText("200 OK")).toBeVisible();
      const splitter = page.getByRole("separator", { name: "Resize response" });
      await expect(splitter).toHaveAttribute("aria-orientation", "vertical");
      await noOverflow(page);
      await shot(page, "response");

      await page.setViewportSize({ width: 960, height: 600 });
      await page.getByRole("button", { name: "Expand sidebar" }).click();
      await expect(splitter).toHaveAttribute("aria-orientation", "horizontal");
      const visible = await page.locator(".response-viewer .body-text").evaluate((el) => {
        const viewer = el.closest(".response-viewer")!.getBoundingClientRect();
        return viewer.bottom - el.getBoundingClientRect().top;
      });
      expect(visible).toBeGreaterThanOrEqual(80);
      await noOverflow(page);
      await shot(page, "960-stacked");
    });

    test("shows a request in flight and a failed one", async ({ page }) => {
      await openScratch(page);
      await send(page, "/slow");
      await expect(page.getByText("Sending request…")).toBeVisible();
      await expect(page.locator(".response-skeleton")).toBeVisible();
      await shot(page, "sending");
      await page.getByRole("button", { name: "Cancel" }).click();

      await send(page, "/error");
      await expect(page.getByRole("alert").filter({ hasText: "Could not connect to localhost." })).toBeVisible();
      await expect(page.getByRole("button", { name: "Retry" })).toBeVisible();
      await shot(page, "failed");
    });

    test("filters collections and starts from an empty workspace", async ({ page }) => {
      await page.getByRole("searchbox", { name: "Filter collections" }).fill("health");
      await expect(page.getByRole("treeitem", { name: "Health" })).toBeVisible();
      await page.getByRole("searchbox", { name: "Filter collections" }).fill("nothing like this");
      await expect(page.getByText("No matches.")).toBeVisible();

      await page.getByRole("button", { name: "Close Welcome" }).click();
      await expect(page.getByRole("heading", { name: "No request open" })).toBeVisible();
      await shot(page, "empty");
    });
  });
}

async function newScratch(page: Page, kind: string) {
  await page.getByRole("button", { name: /^Scratch/ }).click();
  await page.getByRole("menuitem", { name: "New Request" }).click();
  await page.getByRole("menuitem", { name: kind }).click();
}

const fieldBorder = (page: Page) =>
  page.getByLabel("URL").evaluate((el) => {
    const box = el.closest(".url-box, .request-line > .url-field")!;
    return [getComputedStyle(box).borderTopStyle, box.getBoundingClientRect().height] as const;
  });

test.describe("API client, other protocols", () => {
  for (const kind of ["HTTP", "WebSocket", "gRPC"]) {
    test(`draws a box around the empty ${kind} URL`, async ({ page }) => {
      await mockTauri(page);
      await installGrpcFake(page);
      await page.goto("/");
      await newScratch(page, kind);
      const [style, height] = await fieldBorder(page);
      expect(style).toBe("solid");
      expect(height).toBeGreaterThanOrEqual(34);
    });
  }

  test("shows an empty GraphQL query editor as an editor, with every tab on screen", async ({ page }) => {
    await mockTauri(page);
    await page.goto("/");
    await newScratch(page, "GraphQL");
    await page.getByRole("tab", { name: "Query" }).click();
    const editor = page.locator(".request-pane .cm-editor").first();
    await expect(editor).toHaveCSS("border-top-style", "solid");
    expect((await editor.boundingBox())?.height).toBeGreaterThanOrEqual(160);
    await expect(page.getByRole("tab", { name: "Settings" })).toBeInViewport({ ratio: 1 });
  });

  test("draws boxes around the WebSocket message editor and the SOAPAction field", async ({ page }) => {
    await mockTauri(page);
    await page.goto("/");
    await newScratch(page, "WebSocket");
    await expect(page.locator(".response-pane .cm-editor").first()).toHaveCSS("border-top-style", "solid");
    await page.getByRole("menuitem", { name: "New Request" }).click();
    await page.getByRole("menuitem", { name: "SOAP" }).click();
    await page.getByRole("tab", { name: "SOAP", exact: true }).click();
    await expect(page.locator(".soap-panel .cm-editor").first()).toHaveCSS("border-top-style", "solid");
  });
});
