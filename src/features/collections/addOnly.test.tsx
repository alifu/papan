import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CollectionTree } from "../../ipc/bindings";
import { makeTree } from "../../test/fixtures";
import { useToastStore } from "../../ui/toastStore";
import * as api from "./api";
import { CollectionsPanel } from "./CollectionsPanel";
import { expandKey, useCollectionsStore } from "./collectionsStore";

vi.mock("./api");

const tree = (addOnly: boolean): CollectionTree => {
  const made = makeTree();
  return { ...made, collection: { ...made.collection, add_only: addOnly } };
};

function show(addOnly: boolean) {
  useCollectionsStore.setState({
    trees: [tree(addOnly)],
    expanded: new Set([expandKey("c1", "")]),
  });
  render(<CollectionsPanel />);
}

const openMenu = () =>
  userEvent.click(screen.getByRole("menuitem", { name: "Actions for My API" }));

describe("add-only collections", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    useCollectionsStore.setState(useCollectionsStore.getInitialState(), true);
    useCollectionsStore.setState({ status: "ready" });
    useToastStore.setState({ toasts: [] });
  });

  it("is off by default, with no indicator", async () => {
    show(false);

    expect(screen.queryByText("Add-only")).toBeNull();
    await openMenu();
    expect(screen.getByRole("menuitem", { name: "Turn On Add-Only" })).toBeVisible();
  });

  it("turns on from the collection menu and then shows the indicator", async () => {
    vi.mocked(api.setAddOnly).mockResolvedValue(null);
    vi.mocked(api.readTree).mockResolvedValue(tree(true));
    show(false);

    await openMenu();
    await userEvent.click(screen.getByRole("menuitem", { name: "Turn On Add-Only" }));

    expect(api.setAddOnly).toHaveBeenCalledWith("c1", true);
    expect(await screen.findByText("Add-only")).toBeVisible();
  });

  it("turns off from the collection menu", async () => {
    vi.mocked(api.setAddOnly).mockResolvedValue(null);
    vi.mocked(api.readTree).mockResolvedValue(tree(false));
    show(true);

    await openMenu();
    await userEvent.click(screen.getByRole("menuitem", { name: "Turn Off Add-Only" }));

    expect(api.setAddOnly).toHaveBeenCalledWith("c1", false);
  });
});
