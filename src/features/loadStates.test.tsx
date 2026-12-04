import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { makeTree } from "../test/fixtures";
import { useToastStore } from "../ui/toastStore";
import { CollectionsPanel } from "./collections/CollectionsPanel";
import * as collectionsApi from "./collections/api";
import { useCollectionsStore } from "./collections/collectionsStore";
import * as cookiesApi from "./cookies/api";
import { CookieManager } from "./cookies/CookieManager";
import * as envApi from "./environments/api";
import { EnvManager } from "./environments/EnvManager";
import { useEnvStore } from "./environments/envStore";
import * as gitApi from "./git/api";
import { GitDialog } from "./git/GitDialog";
import * as historyApi from "./history/api";
import { HistoryPanel } from "./history/HistoryPanel";
import { useHistoryStore } from "./history/historyStore";
import * as journeysApi from "./journeys/api";
import { JourneysPanel } from "./journeys/JourneysPanel";
import { NoJourney } from "./journeys/JourneyStates";
import { useJourneyStore } from "./journeys/journeyStore";
import * as mocksApi from "./mocks/api";
import { MocksPanel } from "./mocks/MocksPanel";
import { NoMock } from "./mocks/MockStates";
import { useMockStore } from "./mocks/mockStore";
import * as networkApi from "./network/api";
import { NetworkDialog } from "./network/NetworkDialog";
import { useNetworkStore } from "./network/networkStore";
import * as scratchApi from "./scratch/api";
import { ScratchPanel } from "./scratch/ScratchPanel";
import { useScratchStore } from "./scratch/scratchStore";
import * as webhooksApi from "./webhooks/api";
import { WebhooksPanel } from "./webhooks/WebhooksPanel";
import { NoListener } from "./webhooks/WebhookStates";
import { useWebhookStore } from "./webhooks/webhookStore";

vi.mock("./collections/api");
vi.mock("./cookies/api");
vi.mock("./git/api");
vi.mock("./network/api");
vi.mock("./environments/api");
vi.mock("./history/api");
vi.mock("./journeys/api");
vi.mock("./mocks/api");
vi.mock("./scratch/api");
vi.mock("./webhooks/api");

const never = () => new Promise<never>(() => {});
const broken = () => Promise.reject(new Error("Disk gone"));

beforeEach(() => {
  vi.resetAllMocks();
  useToastStore.setState({ toasts: [] });
  useCollectionsStore.setState(useCollectionsStore.getInitialState(), true);
  useScratchStore.setState(useScratchStore.getInitialState(), true);
  useHistoryStore.setState(useHistoryStore.getInitialState(), true);
  useWebhookStore.setState(useWebhookStore.getInitialState(), true);
  useMockStore.setState(useMockStore.getInitialState(), true);
  useJourneyStore.setState(useJourneyStore.getInitialState(), true);
  useEnvStore.setState(useEnvStore.getInitialState(), true);
  useNetworkStore.setState(useNetworkStore.getInitialState(), true);
});

const lists = [
  {
    what: "scratch requests",
    empty: "No scratch requests yet.",
    view: () => <ScratchPanel />,
    call: () => vi.mocked(scratchApi.listScratch),
    start: () => void useScratchStore.getState().load(),
  },
  {
    what: "history",
    empty: "No requests sent yet.",
    view: () => <HistoryPanel />,
    call: () => vi.mocked(historyApi.listHistory),
    start: () => {},
  },
  {
    what: "collections",
    empty: "No collections yet.",
    view: () => <CollectionsPanel />,
    call: () => vi.mocked(collectionsApi.listCollections),
    start: () => void useCollectionsStore.getState().load(),
  },
  {
    what: "webhook listeners",
    empty: "No webhook listeners yet.",
    view: () => <WebhooksPanel />,
    call: () => vi.mocked(webhooksApi.listWebhooks),
    start: () => void useWebhookStore.getState().load(),
  },
  {
    what: "mock servers",
    empty: "No mock servers yet.",
    view: () => <MocksPanel />,
    call: () => vi.mocked(mocksApi.listMocks),
    start: () => useCollectionsStore.setState({ trees: [makeTree()], status: "ready" }),
  },
  {
    what: "journeys",
    empty: "No journeys yet.",
    view: () => <JourneysPanel />,
    call: () => vi.mocked(journeysApi.listJourneys),
    start: () => useCollectionsStore.setState({ trees: [makeTree()], status: "ready" }),
  },
];

describe.each(lists)("the $what list", ({ what, empty, view, call, start }) => {
  it("says it is loading, not that there is nothing", () => {
    call().mockImplementation(never);
    start();
    render(view());
    expect(screen.getByText(`Loading ${what}…`)).toBeVisible();
    expect(screen.queryByText(empty)).not.toBeInTheDocument();
  });

  it("says a read failed and reads again on Retry", async () => {
    call().mockImplementationOnce(broken).mockResolvedValue([] as never);
    start();
    render(view());
    expect(await screen.findByRole("alert")).toHaveTextContent(`Could not read ${what}.`);
    expect(screen.queryByText(empty)).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: `Retry reading ${what}` }));
    expect(await screen.findByText(empty)).toBeVisible();
  });
});

describe("main areas with nothing open", () => {
  it.each([
    { what: "mock servers", view: () => <NoMock />, call: () => vi.mocked(mocksApi.listMocks), claim: "No mock servers yet" },
    { what: "journeys", view: () => <NoJourney />, call: () => vi.mocked(journeysApi.listJourneys), claim: "No journeys yet" },
  ])("do not claim there are no $what before the read answers", async ({ what, view, call, claim }) => {
    call().mockImplementation(broken);
    useCollectionsStore.setState({ trees: [makeTree()], status: "ready" });
    render(view());
    expect(await screen.findByRole("alert")).toHaveTextContent(`Could not read ${what}.`);
    expect(screen.queryByRole("heading", { name: claim })).not.toBeInTheDocument();
  });

  it("do not claim there are no listeners while they load", () => {
    render(<NoListener />);
    expect(screen.getByText("Loading webhook listeners…")).toBeVisible();
    expect(screen.queryByRole("heading", { name: "No listeners yet" })).not.toBeInTheDocument();
  });
});

describe("dialogs", () => {
  it.each([
    { what: "network settings", view: () => <NetworkDialog onClose={vi.fn()} />, call: () => vi.mocked(networkApi.readNetworkSettings) },
    { what: "Git status", view: () => <GitDialog collectionId="c1" onClose={vi.fn()} />, call: () => vi.mocked(gitApi.status) },
  ])("$what: a failed read offers Retry instead of loading forever", async ({ what, view, call }) => {
    call().mockImplementationOnce(broken).mockImplementation(never);
    render(view());
    await userEvent.click(await screen.findByRole("button", { name: `Retry reading ${what}` }));
    expect(call()).toHaveBeenCalledTimes(2);
    expect(screen.getByText(`Loading ${what}…`)).toBeVisible();
  });

  it("the variable editor offers Retry after a failed read", async () => {
    vi.mocked(envApi.readVariables).mockImplementationOnce(broken).mockResolvedValue([]);
    render(<EnvManager collectionId={null} onClose={vi.fn()} />);
    await userEvent.click(await screen.findByRole("button", { name: "Retry reading variables" }));
    expect(await screen.findByLabelText("Variable name 1")).toBeVisible();
  });

  it("the cookie manager does not call a failed read an empty jar", async () => {
    vi.mocked(cookiesApi.listCookies).mockImplementationOnce(broken).mockResolvedValue([]);
    render(<CookieManager location={{ scope: "scratch", id: "a" }} onClose={vi.fn()} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not read cookies.");
    expect(screen.queryByText("No cookies.")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Retry reading cookies" }));
    expect(await screen.findByText("No cookies.")).toBeVisible();
  });
});

describe("request logs", () => {
  it("remember that a read failed", async () => {
    vi.mocked(mocksApi.mockLog).mockImplementation(broken);
    vi.mocked(webhooksApi.listCaptures).mockImplementation(broken);
    await useMockStore.getState().loadLog("c1", "a.mock.json");
    await useWebhookStore.getState().loadCaptures("w1");
    expect(Object.values(useMockStore.getState().logFailed)).toEqual([true]);
    expect(useWebhookStore.getState().captureFailed).toEqual({ w1: true });
  });
});
