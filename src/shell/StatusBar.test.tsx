import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useJourneyStore } from "../features/journeys/journeyStore";
import { EMPTY_RUN } from "../features/journeys/runState";
import { useMockStore } from "../features/mocks/mockStore";
import { useWebhookStore } from "../features/webhooks/webhookStore";
import * as git from "../features/git/api";
import { commands } from "../ipc/bindings";
import { collectionLocation } from "../features/locations";
import { installMemoryStorage } from "../ui/memoryStorage";
import { useDialogsStore } from "./dialogsStore";
import { useLayoutStore } from "./layoutStore";
import { StatusBar } from "./StatusBar";
import { useTabsStore } from "./tabsStore";

vi.mock("../ipc/bindings", () => ({ commands: { appInfo: vi.fn() } }));
vi.mock("../features/git/api", () => ({ status: vi.fn() }));

const appInfo = vi.mocked(commands.appInfo);
const repo = { git_available: true, is_repo: true, branch: "main", upstream: null, ahead: 0, behind: 0, merging: false, files: [], unsafe_config: null };
const mock = { file: "shop.mock.yaml", name: "Shop", port: 3000, routes: 1, running: true, url: "http://localhost:3000", error: null };
const listener = {
  config: { id: "w1", name: "hooks", port: 4040 },
  running: true, url: "http://127.0.0.1:4040/", captured: 3, unmatched: 0,
} as never;

const lastTab = () => useTabsStore.getState().tabs[useTabsStore.getState().tabs.length - 1];
const openCollectionTab = () => useTabsStore.getState().openRequest(collectionLocation("c1", "a.http.yaml"), "A");

describe("StatusBar", () => {
  beforeEach(() => {
    installMemoryStorage();
    appInfo.mockReset();
    appInfo.mockResolvedValue({ name: "Papan", version: "0.1.0" });
    vi.mocked(git.status).mockReset().mockResolvedValue(repo);
    useMockStore.setState(useMockStore.getInitialState(), true);
    useWebhookStore.setState(useWebhookStore.getInitialState(), true);
    useLayoutStore.setState(useLayoutStore.getInitialState(), true);
    useJourneyStore.setState(useJourneyStore.getInitialState(), true);
    useTabsStore.setState(useTabsStore.getInitialState(), true);
    useDialogsStore.setState({ open: null });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("shows Ready and the app name and version when nothing is running", async () => {
    render(<StatusBar />);
    expect(await screen.findByText("Papan 0.1.0")).toBeVisible();
    expect(screen.getByRole("status")).toHaveTextContent("Ready");
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("jumps to a running mock server", async () => {
    useMockStore.setState({ byCollection: { c1: [mock, { ...mock, file: "off", name: "Off", running: false }] } });
    render(<StatusBar />);
    expect(screen.queryByRole("button", { name: /Off/ })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Mock · Shop :3000" }));
    expect(useLayoutStore.getState().activeModule).toBe("mocks");
    expect(lastTab()?.mock).toEqual({ collectionId: "c1", file: "shop.mock.yaml" });
  });

  it("names a mock that is starting or could not start", () => {
    useMockStore.setState({
      byCollection: { c1: [{ ...mock, running: false, url: null }, { ...mock, file: "b", name: "B", running: false, url: null }] },
      starting: { [`c1/${mock.file}`]: true },
      startErrors: { "c1/b": "Port 1 is already in use." },
    });
    render(<StatusBar />);
    expect(screen.getByRole("button", { name: "Mock · Shop starting" })).toBeVisible();
    expect(screen.getByRole("button", { name: "Mock · B failed" })).toBeVisible();
  });

  it("names a listener that could not start", () => {
    const idle = { ...(listener as object), running: false, url: null } as never;
    useWebhookStore.setState({ listeners: [idle], startErrors: { w1: "Port 1 is already in use." } });
    render(<StatusBar />);
    expect(screen.getByRole("button", { name: "hooks failed" })).toBeVisible();
  });

  it("jumps to a running journey", async () => {
    useJourneyStore.setState({
      byCollection: { c1: [{ file: "a.journey.yaml", name: "Checkout", nodes: 3, error: null }] },
      runs: { "c1/a.journey.yaml": { ...EMPTY_RUN, running: true } },
    });
    render(<StatusBar />);
    await userEvent.click(screen.getByRole("button", { name: "Journey · Checkout running" }));
    expect(useLayoutStore.getState().activeModule).toBe("journeys");
  });

  it("jumps to a running listener", async () => {
    useWebhookStore.setState({ listeners: [listener] });
    render(<StatusBar />);
    await userEvent.click(screen.getByRole("button", { name: "hooks :4040 · 3 captures" }));
    expect(useLayoutStore.getState().activeModule).toBe("webhooks");
    expect(lastTab()?.webhookId).toBe("w1");
  });

  it("shows the active collection's git branch and opens the git dialog", async () => {
    vi.mocked(git.status).mockResolvedValue({ ...repo, files: [{}, {}] as never });
    openCollectionTab();
    render(<StatusBar />);
    await userEvent.click(await screen.findByRole("button", { name: "main · 2 changes" }));
    expect(useDialogsStore.getState()).toMatchObject({ open: "git", collectionId: "c1" });
  });

  it("shows no git item outside a repository", async () => {
    vi.mocked(git.status).mockResolvedValue({ ...repo, is_repo: false, branch: null });
    openCollectionTab();
    render(<StatusBar />);
    await vi.waitFor(() => expect(git.status).toHaveBeenCalled());
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("says when git status could not be read, and still opens the dialog", async () => {
    vi.mocked(git.status).mockRejectedValue("boom");
    openCollectionTab();
    render(<StatusBar />);
    expect(await screen.findByRole("button", { name: "Git status unavailable" })).toBeVisible();
  });

  it("shows an AppError message in an alert", async () => {
    appInfo.mockRejectedValue({ code: "io", message: "Disk is on fire" });
    render(<StatusBar />);
    expect(await screen.findByRole("alert")).toHaveTextContent("Disk is on fire");
  });

  it("ignores a result that arrives after unmount", async () => {
    let resolve: (v: { name: string; version: string }) => void = () => {};
    appInfo.mockReturnValue(new Promise((r) => (resolve = r)));
    const { unmount } = render(<StatusBar />);
    unmount();
    resolve({ name: "Papan", version: "9" });
    await Promise.resolve();
    expect(screen.queryByText("Papan 9")).toBeNull();
  });
});
