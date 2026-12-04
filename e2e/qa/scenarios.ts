import { expect, type Page } from "@playwright/test";
import { installGrpcFake } from "../grpcMock";
import { installMockServerFake } from "../mockServerMock";
import { mockTauri } from "../tauriMock";
import { installWsFake } from "../wsMock";
import { installGitFake } from "./gitMock";

export const THEMES = ["Light", "Dark"] as const;
export type Theme = (typeof THEMES)[number];

declare global {
  interface Window {
    __calls: string[];
  }
}

const click = (page: Page, role: Parameters<Page["getByRole"]>[0], name: string | RegExp, exact = true) =>
  page.getByRole(role, typeof name === "string" ? { name, exact } : { name }).first().click();

const rail = (page: Page, name: string) => page.getByRole("navigation", { name: "Modules" }).getByRole("button", { name, exact: true }).click();

async function more(page: Page, item: string) {
  await click(page, "menuitem", "More");
  await click(page, "menuitem", item);
}

async function openScratch(page: Page) {
  await click(page, "button", /^Scratch/);
  await click(page, "button", /Quick check/);
  await expect(page.getByLabel("URL")).toBeVisible();
}

async function send(page: Page, path: string) {
  await openScratch(page);
  await page.getByLabel("URL").fill(`http://localhost${path}`);
  await click(page, "button", "Send");
}

async function section(page: Page, name: string) {
  await send(page, "/json");
  await page.getByRole("tab", { name: new RegExp(`^${name}`) }).first().click();
}

async function newKind(page: Page, kind: string) {
  await click(page, "button", /^Scratch/);
  await click(page, "menuitem", "New Request");
  await click(page, "menuitem", kind);
  await expect(page.getByRole("tab", { name: "Untitled" })).toBeVisible();
}

async function shop(page: Page) {
  await rail(page, "Mocks");
  await click(page, "button", /^Shop, /);
}

async function runningShop(page: Page) {
  await shop(page);
  await click(page, "button", "Start server");
  await expect(page.getByRole("button", { name: "Stop server" })).toBeVisible();
}

const JOURNEY = {
  name: "Checkout",
  settings: { on_failure: "stop" },
  nodes: [
    { id: "n1", type: "start", x: 0, y: 0 },
    { id: "n2", type: "request", label: "Login", request: "auth/login.http.yaml", x: 260, y: 0 },
    { id: "n3", type: "assert", label: "Created", check: { source: "status", op: "eq", value: "201" }, x: 410, y: 190 },
  ],
  // Deliberately untidy, so Tidy up has something to do.
  edges: [
    { id: "e1", from: "n1", to: "n2" },
    { id: "e2", from: "n2", to: "n3" },
  ],
};

async function journey(page: Page) {
  await page.evaluate((value) => {
    const w = window as unknown as { __handlers: Record<string, (a: unknown) => unknown> };
    w.__handlers.save_journey!({ collectionId: "c1", file: "checkout.journey.yaml", journey: value });
  }, JOURNEY);
  await rail(page, "Journeys");
  await click(page, "button", /^Checkout, /);
  await expect(page.getByLabel("Journey canvas").locator(".react-flow__node")).toHaveCount(3);
}

async function listener(page: Page) {
  await rail(page, "Webhooks");
  await page.getByRole("tabpanel").getByRole("button", { name: "New listener" }).click();
  await expect(page.getByRole("button", { name: "Start listener" })).toBeVisible();
}

async function captures(page: Page) {
  await listener(page);
  await click(page, "button", "Start listener");
  await expect(page.getByRole("heading", { name: "Waiting for the first request" })).toBeVisible();
  await page.evaluate(() => {
    window.__webhookCapture("w1", { method: "POST", path: "/hooks", body: '{"id":1}' });
    window.__webhookCapture("w1", { method: "DELETE", path: "/hooks/1", body: "{}" });
  });
  await expect(page.getByRole("region", { name: "Capture detail" })).toBeVisible();
}

export const SCENARIOS: Readonly<Record<string, (page: Page) => Promise<void>>> = {
  welcome: async () => {},
  "no-request": (page) => click(page, "button", "Close Welcome"),
  response: async (page) => {
    await send(page, "/json");
    await expect(page.getByText("200 OK")).toBeVisible();
  },
  "request-failed": (page) => send(page, "/error"),
  "request-headers": (page) => section(page, "Headers"),
  "request-body": (page) => section(page, "Body"),
  "request-auth": (page) => section(page, "Auth"),
  "request-scripts": (page) => section(page, "Scripts"),
  "request-settings": (page) => section(page, "Settings"),
  "collection-tree": async (page) => {
    await page.getByRole("treeitem", { name: "Demo API", exact: true }).click();
    await click(page, "button", /^History/);
  },
  graphql: (page) => newKind(page, "GraphQL"),
  grpc: (page) => newKind(page, "gRPC"),
  websocket: (page) => newKind(page, "WebSocket"),
  soap: (page) => newKind(page, "SOAP"),
  "mocks-none-open": (page) => rail(page, "Mocks"),
  "mock-stopped": shop,
  "mock-running": runningShop,
  "journeys-empty": (page) => rail(page, "Journeys"),
  "journey-edit": journey,
  "journey-run": async (page) => {
    await journey(page);
    await click(page, "button", "Run");
    await expect(page.getByRole("heading", { name: /^(Passed|Failed)/ })).toBeVisible();
  },
  "webhooks-empty": (page) => rail(page, "Webhooks"),
  "listener-stopped": listener,
  captures,
  "menu-more": (page) => click(page, "menuitem", "More"),
  "menu-theme": (page) => click(page, "menuitem", "Theme"),
  "dialog-environments": (page) => rail(page, "Environments"),
  "dialog-cookies": async (page) => {
    await openScratch(page);
    await more(page, "Manage cookies…");
  },
  "dialog-network": (page) => more(page, "Network settings…"),
  "dialog-import-curl": (page) => more(page, "Import cURL…"),
  "dialog-import-postman": (page) => more(page, "Import Postman…"),
  "dialog-export-postman": (page) => more(page, "Export to Postman…"),
  "dialog-clone": (page) => more(page, "Clone Repository…"),
  "dialog-git": async (page) => {
    await page.getByRole("treeitem", { name: "Demo API", exact: true }).hover();
    await click(page, "menuitem", "Actions for Demo API");
    await page.getByRole("menuitem", { name: /^Git/ }).click();
    await expect(page.getByRole("dialog")).toBeVisible();
  },
};

/** A fresh app on the fake backend, in the given theme, showing one scenario. */
export async function openScenario(page: Page, theme: Theme, scenario: string): Promise<string[]> {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  await mockTauri(page);
  await installMockServerFake(page);
  // These two tap the event plugin, so they only join the scenarios that need them.
  if (scenario === "grpc") await installGrpcFake(page);
  if (scenario === "websocket") await installWsFake(page);
  await installGitFake(page);
  await page.addInitScript(() => {
    const internals = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__;
    const invoke = internals.invoke.bind(internals);
    window.__calls = [];
    internals.invoke = (cmd, args) => {
      if (!cmd.startsWith("plugin:event|")) window.__calls.push(cmd);
      return invoke(cmd, args);
    };
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText: () => Promise.resolve(void window.__calls.push("clipboard")), readText: () => Promise.resolve("") },
      configurable: true,
    });
  });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Theme" }).click();
  await page.getByRole("menuitemradio", { name: theme }).click();
  await SCENARIOS[scenario]!(page);
  await page.waitForTimeout(250);
  return errors;
}
