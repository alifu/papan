import { beforeEach, describe, expect, it, vi } from "vitest";
import { useToastStore } from "../../ui/toastStore";
import * as api from "./api";
import { MAX_LOG_IN_UI, mockKey, useMockStore } from "./mockStore";

vi.mock("./api");

const entry = (id: number) => ({
  id,
  at_ms: 0,
  method: "GET",
  path: "/",
  query: "",
  headers: [],
  body_text: "",
  body_truncated: false,
  remote: "",
  route_id: null,
  response_id: null,
  status: 200,
  duration_ms: 0,
});

describe("mockStore", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    useMockStore.setState({ byCollection: {}, logs: {} });
  });

  it("keeps the newest log entries only", () => {
    const store = useMockStore.getState();
    for (let id = 1; id <= MAX_LOG_IN_UI + 5; id += 1)
      store.handleLogged({ collection_id: "c", file: "f", entry: entry(id) });
    expect(useMockStore.getState().logs[mockKey("c", "f")]).toBeUndefined();
    useMockStore.getState().flushLogged();
    const log = useMockStore.getState().logs[mockKey("c", "f")]!;
    expect(log).toHaveLength(MAX_LOG_IN_UI);
    expect(log[log.length - 1]?.id).toBe(MAX_LOG_IN_UI + 5);
  });

  it("reloads the list after start and stop", async () => {
    vi.mocked(api.startMock).mockResolvedValue("u");
    vi.mocked(api.stopMock).mockResolvedValue(null);
    vi.mocked(api.listMocks).mockResolvedValue([]);
    expect(await useMockStore.getState().start("c", "f")).toBe(true);
    await useMockStore.getState().stop("c", "f");
    expect(api.listMocks).toHaveBeenCalledTimes(2);
  });

  it("start reports failure without throwing", async () => {
    vi.mocked(api.startMock).mockRejectedValue({
      code: "invalid_input",
      message: "Port in use",
    });
    vi.mocked(api.listMocks).mockResolvedValue([]);
    expect(await useMockStore.getState().start("c", "f")).toBe(false);
  });

  it("applies a burst of events as one update after the flush delay", () => {
    vi.useFakeTimers();
    try {
      let updates = 0;
      const stop = useMockStore.subscribe(() => (updates += 1));
      const store = useMockStore.getState();
      for (let id = 1; id <= 50; id += 1)
        store.handleLogged({ collection_id: "c", file: "f", entry: entry(id) });
      expect(updates).toBe(0);
      vi.advanceTimersByTime(150);
      expect(updates).toBe(1);
      expect(useMockStore.getState().logs[mockKey("c", "f")]).toHaveLength(50);
      stop();
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("starting a mock", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    useMockStore.setState({ byCollection: {}, logs: {}, starting: {}, startErrors: {} });
    vi.mocked(api.listMocks).mockResolvedValue([]);
  });

  it("is marked while it starts", async () => {
    let done: (url: string) => void = () => {};
    vi.mocked(api.startMock).mockReturnValue(new Promise((resolve) => (done = resolve)));
    const started = useMockStore.getState().start("c1", "a");
    expect(useMockStore.getState().starting["c1/a"]).toBe(true);
    done("http://127.0.0.1:1");
    await started;
    expect(useMockStore.getState().starting["c1/a"]).toBeUndefined();
  });

  it("remembers why it failed until it is stopped or started", async () => {
    vi.mocked(api.startMock).mockRejectedValue({ code: "invalid_input", message: "Port 1 is already in use." });
    await useMockStore.getState().start("c1", "a");
    expect(useMockStore.getState().startErrors["c1/a"]).toBe("Port 1 is already in use.");
    vi.mocked(api.stopMock).mockResolvedValue(null);
    await useMockStore.getState().stop("c1", "a");
    expect(useMockStore.getState().startErrors["c1/a"]).toBeUndefined();
  });
});

describe("start failures", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    useToastStore.setState({ toasts: [] });
    useMockStore.setState({ byCollection: {}, logs: {}, starting: {}, startErrors: {} });
    vi.mocked(api.listMocks).mockResolvedValue([]);
  });

  it("adds no toast for a taken port, which the screen explains in place", async () => {
    vi.mocked(api.startMock).mockRejectedValue({ code: "invalid_input", message: "Port 1 is already in use. Choose another." });
    await useMockStore.getState().start("c1", "a");
    expect(useToastStore.getState().toasts).toHaveLength(0);
  });

  it("still toasts any other failure", async () => {
    vi.mocked(api.startMock).mockRejectedValue({ code: "invalid_input", message: "Bad certificate." });
    await useMockStore.getState().start("c1", "a");
    expect(useToastStore.getState().toasts).toHaveLength(1);
  });
});
