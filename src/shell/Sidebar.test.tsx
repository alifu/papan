import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useCollectionsStore } from "../features/collections/collectionsStore";
import { installMemoryStorage } from "../ui/memoryStorage";
import { useDialogsStore } from "./dialogsStore";
import { useLayoutStore } from "./layoutStore";
import { Sidebar } from "./Sidebar";

vi.mock("../features/history/HistoryPanel", () => ({ HistoryPanel: () => <p>history list</p> }));

describe("Sidebar", () => {
  beforeEach(() => {
    installMemoryStorage();
    useLayoutStore.setState(useLayoutStore.getInitialState(), true);
    useDialogsStore.setState({ open: null });
    useCollectionsStore.setState({ status: "ready" });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("shows collections with closed Scratch and History groups in the requests module", () => {
    render(<Sidebar />);
    expect(screen.getByRole("heading", { name: "Collections" })).toBeVisible();
    for (const name of ["Scratch", "History"]) {
      expect(screen.getByRole("button", { name })).toHaveAttribute("aria-expanded", "false");
    }
    expect(screen.getByText("No collections yet.")).toBeVisible();
  });

  it("opens a group and keeps collections visible", async () => {
    render(<Sidebar />);
    await userEvent.click(screen.getByRole("button", { name: "History" }));
    expect(screen.getByRole("region", { name: "History" })).toHaveTextContent("history list");
    expect(screen.getByText("No collections yet.")).toBeVisible();
  });

  it("offers a Postman import in the requests module", async () => {
    render(<Sidebar />);
    await userEvent.click(screen.getByRole("button", { name: "Import Postman collection" }));
    expect(useDialogsStore.getState().open).toBe("import-postman");
  });

  it.each([
    ["mocks", "Mock servers"],
    ["journeys", "Journeys"],
    ["webhooks", "Listeners"],
  ] as const)("shows the %s sidebar", (module, heading) => {
    useLayoutStore.setState({ activeModule: module });
    render(<Sidebar />);
    expect(screen.getByRole("heading", { name: heading })).toBeVisible();
    expect(screen.queryByRole("button", { name: "Scratch" })).toBeNull();
  });
});
