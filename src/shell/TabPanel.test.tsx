import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { emptyContent } from "../features/request/content";
import { TabPanel } from "./TabPanel";
import { useTabsStore } from "./tabsStore";

vi.mock("../features/scratch/api", () => ({
  createScratch: vi
    .fn()
    .mockResolvedValue({ id: "s1", name: "Untitled", method: "GET" }),
}));
vi.mock("../features/collections/api", () => ({
  readRequest: vi
    .fn()
    .mockResolvedValue({ name: "Untitled", content: emptyContent() }),
  writeRequest: vi.fn(),
  subscribeCollectionChanged: vi.fn(),
}));

vi.mock("../features/response/ResponseViewer", () => ({
  ResponseViewer: () => null,
}));

describe("TabPanel", () => {
  beforeEach(() => {
    useTabsStore.setState(useTabsStore.getInitialState(), true);
  });

  it("shows the welcome page", () => {
    render(<TabPanel />);
    expect(
      screen.getByRole("heading", { name: "Welcome to Papan" }),
    ).toBeVisible();
    expect(screen.getAllByRole("listitem")).toHaveLength(6);
  });

  it("renders the request editor for a request tab", async () => {
    useTabsStore
      .getState()
      .openRequest({ scope: "scratch", id: "s1" }, "Untitled");
    render(<TabPanel />);
    expect(await screen.findByLabelText("URL")).toBeVisible();
    expect(screen.getAllByRole("tabpanel")[0]).toHaveAttribute(
      "aria-labelledby",
      "tab-button-tab-1",
    );
  });

  it("shows an empty state with a way to start when no tabs are open", async () => {
    useTabsStore.getState().closeTab("welcome");
    render(<TabPanel />);
    expect(screen.getByRole("heading", { name: "No request open" })).toBeVisible();
    expect(screen.getByRole("button", { name: "New collection" })).toBeVisible();

    await userEvent.click(screen.getByRole("button", { name: "New request" }));
    await vi.waitFor(() =>
      expect(useTabsStore.getState().tabs).toHaveLength(1),
    );
  });

  it("renders the webhook view for a webhook tab, once its code has loaded", async () => {
    useTabsStore.getState().openWebhook("missing", "Hook");
    render(<TabPanel />);
    expect(await screen.findByText("This listener no longer exists.")).toBeVisible();
  });
});
