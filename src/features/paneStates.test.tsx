import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { makeTree } from "../test/fixtures";
import { useToastStore } from "../ui/toastStore";
import { emptyContent } from "./request/content";
import * as collectionsApi from "./collections/api";
import { useCollectionsStore } from "./collections/collectionsStore";
import { ScriptsDialog } from "./collections/ScriptsDialog";
import * as envApi from "./environments/api";
import * as journeysApi from "./journeys/api";
import { useJourneyDraftStore } from "./journeys/journeyDraftStore";
import { JourneyTab } from "./journeys/JourneyTab";
import * as mocksApi from "./mocks/api";
import { useMockDraftStore } from "./mocks/mockDraftStore";
import { MockTab } from "./mocks/MockTab";
import { ExportPostmanDialog } from "./postman/ExportPostmanDialog";
import * as soapApi from "./soap/api";
import { makeWsdl } from "./soap/fixtures";
import SoapPanel from "./soap/SoapPanel";

vi.mock("./collections/api");
vi.mock("./environments/api");
vi.mock("./journeys/api");
vi.mock("./mocks/api");
vi.mock("./postman/api");
vi.mock("./soap/api");
vi.mock("../ui/code/CodeEditor", () => import("../ui/code/CodeEditor.mock"));

const never = () => new Promise<never>(() => {});
const broken = () => Promise.reject({ code: "io", message: "Disk gone.", detail: null });

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(collectionsApi.subscribeCollectionChanged).mockResolvedValue(() => {});
  useToastStore.setState({ toasts: [] });
  useCollectionsStore.setState(useCollectionsStore.getInitialState(), true);
  useCollectionsStore.setState({ trees: [makeTree()] });
  useMockDraftStore.setState(useMockDraftStore.getInitialState(), true);
  useJourneyDraftStore.setState(useJourneyDraftStore.getInitialState(), true);
  vi.mocked(mocksApi.listMocks).mockImplementation(never);
  vi.mocked(mocksApi.mockLog).mockImplementation(never);
  vi.mocked(envApi.listEnvironments).mockImplementation(never);
});

describe("a tab that is still being read", () => {
  it("names the mock server it is loading under a heading", () => {
    vi.mocked(mocksApi.readMock).mockImplementation(never);
    render(<MockTab tabId="t1" collectionId="c1" file="shop" />);
    expect(screen.getByRole("heading", { level: 1, name: "Mock server" })).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("Loading mock server…");
  });

  it("names the journey it is loading under a heading", () => {
    vi.mocked(journeysApi.readJourney).mockImplementation(never);
    render(<JourneyTab tabId="t1" collectionId="c1" file="checkout" />);
    expect(screen.getByRole("heading", { level: 1, name: "Journey" })).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("Loading journey…");
  });
});

describe("the scripts dialog", () => {
  const target = { scope: "folder", collection_id: "c1", path: "auth" } as const;

  it("stays open when the scripts cannot be read, and reads them again on Retry", async () => {
    vi.mocked(collectionsApi.readScripts)
      .mockImplementationOnce(broken)
      .mockResolvedValue({ enabled: false, pre_request: "a();", post_response: "" });
    const onClose = vi.fn();
    render(<ScriptsDialog title="Folder scripts" target={target} onClose={onClose} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not read scripts.");
    expect(onClose).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
    await userEvent.click(screen.getByRole("button", { name: "Retry reading scripts" }));
    expect(await screen.findByLabelText("Pre-request script")).toHaveValue("a();");
  });
});

describe("the Postman export environment list", () => {
  it("says it is loading", () => {
    render(<ExportPostmanDialog collectionId="c1" onClose={vi.fn()} />);
    expect(screen.getByRole("status")).toHaveTextContent("Loading environments…");
  });

  it("says it could not be read, and reads it again on Retry", async () => {
    vi.mocked(envApi.listEnvironments)
      .mockImplementationOnce(broken)
      .mockResolvedValue({ environments: [{ env: "dev", name: "Dev" } as never], selected: null });
    render(<ExportPostmanDialog collectionId="c1" onClose={vi.fn()} />);
    await userEvent.click(await screen.findByRole("button", { name: "Retry reading environments" }));
    expect(await screen.findByLabelText("Dev")).not.toBeChecked();
    expect(screen.queryByText("Could not read environments.")).toBeNull();
  });
});

describe("the cached WSDL", () => {
  const wsdl = { url: "http://h/svc?wsdl", file: "", service: "Calc", port: "CalcSoap12", operation: "Add" };
  const content = { ...emptyContent(), kind: "soap" as const, soap: { version: "1.2" as const, action: "", wsdl } };
  const location = { scope: "scratch" as const, id: "s1" };

  it("says it is loading", () => {
    vi.mocked(soapApi.readCachedWsdl).mockImplementation(never);
    render(<SoapPanel location={location} content={content} onChange={vi.fn()} />);
    expect(screen.getByRole("status")).toHaveTextContent("Loading the WSDL…");
  });

  it("says it could not be read, and reads it again on Retry", async () => {
    vi.mocked(soapApi.readCachedWsdl).mockImplementationOnce(broken).mockResolvedValue(makeWsdl());
    render(<SoapPanel location={location} content={content} onChange={vi.fn()} />);
    await userEvent.click(await screen.findByRole("button", { name: "Retry reading the WSDL" }));
    expect(await screen.findByRole("button", { name: "Add" })).toBeInTheDocument();
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
