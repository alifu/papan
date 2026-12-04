import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useTabsStore } from "../../shell/tabsStore";
import { makeTree } from "../../test/fixtures";
import { useCollectionsStore } from "../collections/collectionsStore";
import * as api from "./api";
import { NoMock } from "./MockStates";
import { useMockStore } from "./mockStore";

vi.mock("./api");

const summary = { file: "a.mock.yaml", name: "A", port: 0, routes: 0, running: false, url: null, error: null };

describe("NoMock", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    useCollectionsStore.setState({ trees: [makeTree()], status: "ready" });
    useMockStore.setState({ byCollection: {}, logs: {}, starting: {}, startErrors: {} });
    useTabsStore.setState({ tabs: [], activeTabId: null });
    vi.mocked(api.listMocks).mockResolvedValue([]);
  });

  it("explains what a mock server is and makes the first one", async () => {
    vi.mocked(api.saveMock).mockResolvedValue(summary);
    render(<NoMock />);
    expect(await screen.findByRole("heading", { name: "No mock servers yet" })).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "New mock server" }));
    await vi.waitFor(() => expect(useTabsStore.getState().tabs).toHaveLength(1));
  });

  it("points at the sidebar when there are servers", async () => {
    vi.mocked(api.listMocks).mockResolvedValue([summary]);
    render(<NoMock />);
    expect(await screen.findByRole("heading", { name: "No mock server open" })).toBeVisible();
  });

  it("asks for a collection first when there is none", () => {
    useCollectionsStore.setState({ trees: [] });
    render(<NoMock />);
    expect(screen.getByRole("button", { name: "New collection" })).toBeVisible();
    expect(screen.queryByRole("button", { name: "New mock server" })).toBeNull();
  });
});
