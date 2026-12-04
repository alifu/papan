import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { MockEnvironment, MockSummary } from "../../ipc/bindings";
import { useTabsStore } from "../../shell/tabsStore";
import { useToastStore } from "../../ui/toastStore";
import * as api from "./api";
import { makeTree } from "../../test/fixtures";
import { useCollectionsStore } from "../collections/collectionsStore";
import { useMockDraftStore } from "./mockDraftStore";
import { MocksPanel } from "./MocksPanel";
import { MockTab } from "./MockTab";
import { newRoute } from "./mockModel";
import { useMockStore } from "./mockStore";

vi.mock("./api");

const stored = (): MockEnvironment => ({
  name: "Users",
  port: 0,
  bind: "loopback",
  prefix: "",
  latency_ms: 0,
  cors: true,
  headers: [],
  routes: [{ ...newRoute(), id: "r1", endpoint: "users/:id" }],
});

const summary = (over: Partial<MockSummary> = {}): MockSummary => ({
  file: "users.mock.yaml",
  name: "Users",
  port: 0,
  routes: 1,
  running: false,
  url: null,
  error: null,
  ...over,
});

/** The sidebar and the tab together: the routes live in the former. */
const show = () => {
  useCollectionsStore.setState({ trees: [makeTree()] });
  useMockDraftStore.setState({ entries: {}, failures: {} });
  useTabsStore.setState({ activeTabId: "t1" });
  return render(
    <>
      <MocksPanel />
      <MockTab collectionId="c1" file="users.mock.yaml" tabId="t1" />
    </>,
  );
};

const addRoute = async (kind: string) => {
  await userEvent.click(await screen.findByRole("menuitem", { name: "Add route" }));
  await userEvent.click(screen.getByRole("menuitem", { name: kind }));
};
const open = async (name: string) => userEvent.click(await screen.findByRole("button", { name }));
const section = async (name: RegExp) => userEvent.click(await screen.findByRole("tab", { name }));

describe("MockTab", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    useToastStore.setState({ toasts: [] });
    useMockStore.setState({ byCollection: { c1: [summary()] }, logs: {}, starting: {}, startErrors: {} });
    useTabsStore.setState({
      tabs: [
        {
          id: "t1",
          kind: "mock",
          title: "Users",
          mock: { collectionId: "c1", file: "users.mock.yaml" },
        },
      ],
    });
    vi.mocked(api.readMock).mockResolvedValue(stored());
    vi.mocked(api.listMocks).mockImplementation(
      async () => useMockStore.getState().byCollection.c1 as MockSummary[],
    );
    vi.mocked(api.mockLog).mockResolvedValue([]);
  });

  it("loads the mock and lists its routes", async () => {
    show();
    expect(await screen.findByRole("heading", { name: "Users" })).toBeVisible();
    expect(
      within(screen.getByRole("list", { name: "Routes" })).getByRole("button", {
        name: "GET /users/:id",
      }),
    ).toBeVisible();
    expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
  });

  it("edits a response and saves the whole mock", async () => {
    vi.mocked(api.saveMock).mockResolvedValue(summary());
    show();
    const status = await screen.findByLabelText("Response 1 status");
    await userEvent.clear(status);
    await userEvent.type(status, "201");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(api.saveMock).toHaveBeenCalledTimes(1);
    const [, file, sent] = vi.mocked(api.saveMock).mock.calls[0]!;
    expect(file).toBe("users.mock.yaml");
    expect(sent.routes?.[0]?.responses?.[0]?.status).toBe(201);
  });

  it("refuses to save an invalid draft and says why", async () => {
    show();
    const status = await screen.findByLabelText("Response 1 status");
    await userEvent.clear(status);
    await userEvent.type(status, "99");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(api.saveMock).not.toHaveBeenCalled();
    expect(useToastStore.getState().toasts[0]?.message).toMatch(/status/);
  });

  it("adds a rule to a response and a route to the mock", async () => {
    show();
    await section(/^Rules/);
    await open("Add rule");
    expect(screen.getByLabelText("Rule 1 target")).toBeVisible();
    await addRoute("HTTP route");
    expect(screen.getAllByRole("button", { name: /^GET \// })).toHaveLength(2);
  });

  it("starts the mock, saving unsaved changes first, and shows its URL", async () => {
    vi.mocked(api.saveMock).mockResolvedValue(summary());
    vi.mocked(api.startMock).mockImplementation(async () => {
      useMockStore.setState({
        byCollection: {
          c1: [summary({ running: true, url: "http://127.0.0.1:4000" })],
        },
      });
      return "http://127.0.0.1:4000";
    });
    show();
    await open("Settings");
    await userEvent.type(screen.getByLabelText("Prefix"), "api");
    await open("Start server");
    expect(api.saveMock).toHaveBeenCalled();
    expect(api.startMock).toHaveBeenCalledWith("c1", "users.mock.yaml");
    expect(await screen.findByText("http://127.0.0.1:4000/api")).toBeVisible();
    expect(screen.getByRole("button", { name: "Stop server" })).toBeVisible();
  });

  it("shows the request log and clears it", async () => {
    useMockStore.setState({
      logs: {
        "c1/users.mock.yaml": [
          {
            id: 1,
            at_ms: 0,
            method: "GET",
            path: "/users/1",
            query: "",
            headers: [{ name: "host", value: "x", enabled: true }],
            body_text: "",
            body_truncated: false,
            remote: "r",
            route_id: "r1",
            response_id: "s",
            status: 200,
            duration_ms: 3,
          },
        ],
      },
    });
    vi.mocked(api.mockLog).mockResolvedValue([
      ...(useMockStore.getState().logs["c1/users.mock.yaml"] ?? []),
    ]);
    vi.mocked(api.clearMockLog).mockResolvedValue(null);
    show();
    await screen.findByRole("heading", { name: "Users" });
    await open("Logs");
    await userEvent.click(
      screen.getByRole("button", { name: /GET \/users\/1/ }),
    );
    expect(
      screen.getByRole("region", { name: "Request detail" }),
    ).toHaveTextContent("host");
    await userEvent.click(screen.getByRole("button", { name: "Clear log" }));
    expect(api.clearMockLog).toHaveBeenCalledWith("c1", "users.mock.yaml");
  });
});

describe("MockTab 11c", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    useToastStore.setState({ toasts: [] });
    useMockStore.setState({ byCollection: { c1: [summary()] }, logs: {}, starting: {}, startErrors: {} });
    useTabsStore.setState({
      tabs: [
        {
          id: "t1",
          kind: "mock",
          title: "Users",
          mock: { collectionId: "c1", file: "users.mock.yaml" },
        },
      ],
    });
    vi.mocked(api.readMock).mockResolvedValue(stored());
    vi.mocked(api.listMocks).mockResolvedValue([summary()]);
    vi.mocked(api.mockLog).mockResolvedValue([]);
  });

  it("saves the HTTPS, proxy and file settings", async () => {
    vi.mocked(api.saveMock).mockResolvedValue(summary());
    show();
    await open("Settings");
    await userEvent.click(screen.getByLabelText("HTTPS"));
    await userEvent.type(
      screen.getByLabelText("Proxy target"),
      "https://api.example.com",
    );
    await open("Logs");
    await userEvent.click(screen.getByRole("button", { name: "GET /users/:id" }));
    await userEvent.type(
      screen.getByLabelText("Response 1 file"),
      "files/a.json",
    );
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    const sent = vi.mocked(api.saveMock).mock.calls[0]![2];
    expect(sent.tls).toBe(true);
    expect(sent.proxy).toBe("https://api.example.com");
    expect(sent.routes?.[0]?.responses?.[0]?.file).toBe("files/a.json");
  });

  it("creates a route from a logged request and shows it", async () => {
    const entry = {
      id: 1,
      at_ms: 0,
      method: "DELETE",
      path: "/things/9",
      query: "",
      headers: [],
      body_text: "",
      body_truncated: false,
      remote: "r",
      route_id: null,
      response_id: null,
      status: 404,
      duration_ms: 1,
    };
    vi.mocked(api.mockLog).mockResolvedValue([entry]);
    show();
    await screen.findByRole("heading", { name: "Users" });
    await open("Logs");
    await userEvent.click(
      await screen.findByRole("button", { name: /DELETE \/things\/9/ }),
    );
    await userEvent.click(
      screen.getByRole("button", { name: "Create route from this request" }),
    );
    expect(
      await screen.findByRole("button", { name: /DELETE \/things\/9/ }),
    ).toBeVisible();
  });
});

describe("MockTab data, fallback and callbacks", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    useToastStore.setState({ toasts: [] });
    useMockStore.setState({ byCollection: { c1: [summary()] }, logs: {}, starting: {}, startErrors: {} });
    useTabsStore.setState({
      tabs: [
        {
          id: "t1",
          kind: "mock",
          title: "Users",
          mock: { collectionId: "c1", file: "users.mock.yaml" },
        },
      ],
    });
    vi.mocked(api.readMock).mockResolvedValue(stored());
    vi.mocked(api.mockLog).mockResolvedValue([]);
    vi.mocked(api.saveMock).mockResolvedValue(summary());
    vi.mocked(api.listMocks).mockResolvedValue([summary()]);
  });

  it("adds a data route with its bucket and saves both", async () => {
    show();
    await addRoute("Data route");
    expect(screen.getByLabelText("Data bucket")).toHaveDisplayValue("users");
    await userEvent.type(screen.getByLabelText("Endpoint"), "people");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    const sent = vi.mocked(api.saveMock).mock.calls[0]![2];
    expect(sent.data).toHaveLength(1);
    expect(sent.routes?.[1]).toMatchObject({
      kind: "crud",
      endpoint: "people",
      id_key: "id",
    });
    expect(sent.routes?.[1]?.bucket).toBe(sent.data?.[0]?.id);
  });

  it("edits bucket JSON, flags invalid JSON and keeps used buckets", async () => {
    show();
    await addRoute("Data route");
    await open("users, 0 items");
    expect(
      screen.getByRole("button", { name: "Remove bucket 1" }),
    ).toBeDisabled();
    const json = screen.getByLabelText("Bucket 1 JSON");
    await userEvent.clear(json);
    await userEvent.type(json, "{{");
    expect(screen.getByRole("alert")).toHaveTextContent(/Not valid JSON/);
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(api.saveMock).not.toHaveBeenCalled();
    expect(useToastStore.getState().toasts[0]?.message).toMatch(
      /not valid JSON/,
    );
  });

  it("adds a fallback response and saves it", async () => {
    show();
    await open("Settings");
    await userEvent.click(
      screen.getByRole("button", { name: "Add fallback response" }),
    );
    const status = screen.getByLabelText("Fallback status");
    await userEvent.clear(status);
    await userEvent.type(status, "418");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(vi.mocked(api.saveMock).mock.calls[0]![2].fallback).toMatchObject({
      status: 418,
    });
    await userEvent.click(
      screen.getByRole("button", { name: "Remove fallback" }),
    );
    expect(
      screen.getByRole("button", { name: "Add fallback response" }),
    ).toBeVisible();
  });

  it("adds a callback to a response and refuses a bad URL", async () => {
    show();
    await section(/^Callbacks/);
    await userEvent.click(
      screen.getByRole("button", { name: "Add Response 1 callback" }),
    );
    await userEvent.type(
      screen.getByLabelText("Response 1 callback 1 URL"),
      "ftp://nope",
    );
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(api.saveMock).not.toHaveBeenCalled();
    expect(useToastStore.getState().toasts[0]?.message).toMatch(/callback/);
    const url = screen.getByLabelText("Response 1 callback 1 URL");
    await userEvent.clear(url);
    await userEvent.type(url, "https://hooks.example.com/x");
    await userEvent.type(
      screen.getByLabelText("Response 1 callback 1 body"),
      "hi",
    );
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(
      vi.mocked(api.saveMock).mock.calls[0]![2].routes?.[0]?.responses?.[0]
        ?.callbacks?.[0],
    ).toMatchObject({
      method: "post",
      url: "https://hooks.example.com/x",
      body: "hi",
    });
    await userEvent.click(
      screen.getByRole("button", { name: "Remove Response 1 callback 1" }),
    );
    expect(screen.queryByLabelText("Response 1 callback 1 URL")).toBeNull();
  });

  it("adds a WebSocket route with a greeting and replies and saves them", async () => {
    show();
    await addRoute("WebSocket route");
    expect(screen.getByRole("button", { name: /^WS \// })).toBeVisible();
    await userEvent.type(screen.getByLabelText("Endpoint"), "chat/:room");
    await userEvent.type(screen.getByLabelText("Greeting"), "hello");
    await userEvent.click(screen.getByRole("button", { name: "Add reply" }));
    await userEvent.type(screen.getByLabelText("Reply 1 message"), "pong");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    const sent = vi.mocked(api.saveMock).mock.calls[0]![2];
    expect(sent.routes?.[1]).toMatchObject({
      kind: "ws",
      endpoint: "chat/:room",
      greeting: "hello",
    });
    expect(sent.routes?.[1]?.responses).toHaveLength(1);
    expect(sent.routes?.[1]?.responses?.[0]).toMatchObject({
      body: "pong",
      default: true,
    });
    await userEvent.click(
      screen.getByRole("button", { name: "Remove reply 1" }),
    );
    expect(screen.queryByLabelText("Reply 1 message")).toBeNull();
  });
});

describe("MockTab states", () => {
  const IN_USE = "Port 3000 is already in use. Choose another port, or 0 for any free port.";

  beforeEach(() => {
    vi.resetAllMocks();
    useToastStore.setState({ toasts: [] });
    useMockStore.setState({ byCollection: { c1: [summary({ port: 3000 })] }, logs: {}, starting: {}, startErrors: {} });
    useTabsStore.setState({ tabs: [{ id: "t1", kind: "mock", title: "Users", mock: { collectionId: "c1", file: "users.mock.yaml" } }] });
    vi.mocked(api.readMock).mockResolvedValue(stored());
    vi.mocked(api.listMocks).mockResolvedValue([summary({ port: 3000 })]);
    vi.mocked(api.mockLog).mockResolvedValue([]);
  });

  it("says it is starting and cannot be started twice", async () => {
    vi.mocked(api.startMock).mockReturnValue(new Promise(() => {}));
    show();
    await open("Start server");
    expect(screen.getByRole("button", { name: "Starting" })).toBeDisabled();
    expect(screen.getByText("localhost:3000 · starting")).toBeVisible();
  });

  it("explains a taken port and leads to the port field", async () => {
    vi.mocked(api.startMock).mockRejectedValue({ code: "invalid_input", message: IN_USE });
    show();
    await open("Start server");
    const banner = await screen.findByRole("alert");
    expect(banner).toHaveTextContent("Port 3000 is already in use");
    expect(screen.getByText("localhost:3000 · port in use")).toBeVisible();
    await userEvent.click(within(banner).getByRole("button", { name: "Change port" }));
    expect(screen.getByLabelText("Port")).toHaveFocus();
  });

  it("offers to read an unreadable mock again", async () => {
    vi.mocked(api.readMock).mockRejectedValueOnce({ code: "invalid_input", message: "Bad file." });
    show();
    expect(await screen.findByRole("alert")).toHaveTextContent("Bad file.");
    await open("Retry");
    expect(await screen.findByRole("heading", { name: "Users" })).toBeVisible();
  });

  it("switches between responses from their cards", async () => {
    show();
    await open("Add response");
    expect(screen.getByLabelText("Response 2 status")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: /^Response 1,/ }));
    expect(screen.getByLabelText("Response 1 status")).toBeVisible();
  });

  it("edits the content type of a response", async () => {
    vi.mocked(api.saveMock).mockResolvedValue(summary());
    show();
    await userEvent.type(await screen.findByLabelText("Response 1 content type"), "text/plain");
    await open("Save");
    expect(vi.mocked(api.saveMock).mock.calls[0]![2].routes?.[0]?.responses?.[0]?.headers).toEqual([{ name: "Content-Type", value: "text/plain", enabled: true }]);
  });

  it("shows the newest hits under the editor", async () => {
    const hit = (id: number) => ({ id, at_ms: Date.now(), method: "GET", path: `/users/${id}`, query: "", headers: [], body_text: "", body_truncated: false, remote: "r", route_id: "r1", response_id: null, status: 200, duration_ms: 3 });
    vi.mocked(api.mockLog).mockResolvedValue([1, 2, 3, 4].map(hit));
    show();
    const live = await screen.findByRole("region", { name: "Live log" });
    expect(await within(live).findByText("4 requests")).toBeVisible();
    expect(within(live).getAllByRole("button")).toHaveLength(3);
    await userEvent.click(within(live).getByRole("button", { name: /\/users\/4/ }));
    expect(screen.getByRole("region", { name: "Request detail" })).toHaveTextContent("/users/4");
  });
});
