import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { PendingRemoval } from "../../ipc/bindings";
import { useTabsStore } from "../../shell/tabsStore";
import * as api from "./api";
import { PendingRemovals } from "./PendingRemovals";

vi.mock("./api");

const item = (id: string, over: Partial<PendingRemoval> = {}): PendingRemoval => ({
  id,
  collection_id: "c1",
  collection_name: "Demo",
  target: { type: "request", path: `${id}.http.yaml` },
  name: id,
  disk_path: `/work/demo/requests/${id}.http.yaml`,
  requests: 1,
  environments: 0,
  changes: [],
  state: "ready",
  seen: `seen-${id}`,
  keeps_other_files: false,
  ...over,
});

const open = async (...items: PendingRemoval[]) => {
  vi.mocked(api.pendingRemovals).mockResolvedValue(items);
  render(<PendingRemovals />);
  await userEvent.click(await screen.findByRole("button", { name: `Pending removals (${items.length})` }));
};

const trashButton = () => screen.getByRole("button", { name: "Move to Trash" });

describe("PendingRemovals", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(api.pendingRemovals).mockResolvedValue([]);
    vi.mocked(api.removeMarked).mockResolvedValue({ removed: [], failed: [] });
    vi.mocked(api.subscribeRemovalsChanged).mockResolvedValue(() => {});
  });

  it("shows nothing while no removal is pending", async () => {
    render(<PendingRemovals />);
    await vi.waitFor(() => expect(api.pendingRemovals).toHaveBeenCalled());
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("moves only what the user selects, and closes its tabs", async () => {
    const closeByLocation = vi.fn();
    useTabsStore.setState({ closeByLocation });
    const chosen = item("login");
    await open(chosen, item("logout"));
    expect(screen.getAllByRole("checkbox").every((box) => !(box as HTMLInputElement).checked)).toBe(true);
    expect(trashButton()).toBeDisabled();
    vi.mocked(api.removeMarked).mockResolvedValue({ removed: [chosen], failed: [] });

    await userEvent.click(screen.getByRole("checkbox", { name: /login/ }));
    await userEvent.click(trashButton());

    expect(api.removeMarked).toHaveBeenCalledWith([{ id: "login", seen: "seen-login" }]);
    expect(closeByLocation).toHaveBeenCalledWith({
      scope: "collection",
      collection_id: "c1",
      path: "login.http.yaml",
    });
  });

  it("shows where an item is and how much goes with it, whatever it is named", async () => {
    const users = { type: "folder", path: "users" } as const;
    await open(
      item("Old draft", { target: users, disk_path: "/work/demo/requests/users", requests: 12 }),
      item("Demo", { target: { type: "collection" }, disk_path: "/work/demo", requests: 1, environments: 2 }),
      item("login"),
    );
    expect(screen.getByRole("checkbox", { name: /Old draft.*\/work\/demo\/requests\/users/ })).toBeEnabled();
    expect(screen.getByText("Holds 12 requests and 0 environments")).toBeInTheDocument();
    expect(screen.getByText("Holds 1 request and 2 environments")).toBeInTheDocument();
    expect(screen.getByText("/work/demo/requests/login.http.yaml")).toBeInTheDocument();
    expect(screen.getAllByText(/^Holds/)).toHaveLength(2);
  });

  it("shows what changed next to the button that confirms it", async () => {
    await open(
      item("users", {
        state: "changed",
        changes: [
          { file: "requests/users/get.http.yaml", change: "edited", details: ["name: Get → Billing", "headers"] },
          { file: "requests/users/new.http.yaml", change: "added", details: [] },
        ],
      }),
    );
    const changes = screen.getByRole("list", { name: "Changes to users" });
    expect(changes).toHaveTextContent("Edited requests/users/get.http.yaml (name: Get → Billing, headers)");
    expect(changes).toHaveTextContent("Added requests/users/new.http.yaml");
  });

  it("does not offer an item that cannot be checked", async () => {
    await open(item("login", { state: "unreadable" }));
    expect(screen.getByRole("checkbox", { name: /login/ })).toBeDisabled();
    expect(screen.getByText("Papan cannot check this item")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Confirm change/ })).toBeNull();
  });

  it("asks to confirm a changed item again before it can be selected", async () => {
    await open(item("login", { state: "changed" }), item("old", { state: "gone" }));
    expect(screen.getByRole("checkbox", { name: /login/ })).toBeDisabled();
    expect(screen.getByRole("checkbox", { name: /old/ })).toBeDisabled();
    expect(screen.getByText("Changed since it was marked")).toBeInTheDocument();
    expect(screen.getByText("Already gone")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Confirm change to login" }));

    expect(api.reconfirmRemoval).toHaveBeenCalledWith({ id: "login", seen: "seen-login" });
  });

  it("keeps an item off the list on request", async () => {
    await open(item("login"));
    await userEvent.click(screen.getByRole("button", { name: "Keep login" }));
    expect(api.dismissRemovals).toHaveBeenCalledWith(["login"]);
  });

  it("says why an item was not moved, and that other files stay", async () => {
    await open(item("demo", { target: { type: "collection" }, keeps_other_files: true }));
    expect(screen.getByText(/other files stay/i)).toBeInTheDocument();
    vi.mocked(api.removeMarked).mockResolvedValue({
      removed: [],
      failed: [{ id: "demo", message: "Could not move it to the Trash." }],
    });

    await userEvent.click(screen.getByRole("checkbox", { name: /demo/ }));
    await userEvent.click(trashButton());

    expect(await screen.findByRole("alert")).toHaveTextContent("Could not move it to the Trash.");
  });
});
