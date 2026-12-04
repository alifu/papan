import { beforeEach, describe, expect, it, vi } from "vitest";
import * as api from "./api";
import { useMockDraftStore } from "./mockDraftStore";
import { newRoute } from "./mockModel";

vi.mock("./api");

const KEY = "c1/a.mock.yaml";
const entry = () => useMockDraftStore.getState().entries[KEY]!;
const load = () => useMockDraftStore.getState().load("c1", "a.mock.yaml");

describe("mock drafts", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    useMockDraftStore.setState({ entries: {}, failures: {} });
    vi.mocked(api.readMock).mockResolvedValue({ name: "A", routes: [{ ...newRoute(), id: "r1" }] });
  });

  it("loads a mock into a clean draft", async () => {
    await load();
    expect(entry().draft.name).toBe("A");
    expect(entry().draft).toBe(entry().saved);
    expect(entry().view).toBe("route");
  });

  it("keeps unsaved edits when loaded again, and rereads a clean one", async () => {
    await load();
    useMockDraftStore.getState().edit(KEY, { ...entry().draft, name: "B" });
    await load();
    expect(entry().draft.name).toBe("B");
    useMockDraftStore.getState().markSaved(KEY, entry().draft);
    await load();
    expect(entry().draft.name).toBe("A");
  });

  it("adds routes of each kind and selects them", async () => {
    await load();
    useMockDraftStore.getState().addRoute(KEY, "ws");
    expect(entry().draft.routes).toHaveLength(2);
    expect(entry().selected).toBe(1);
    useMockDraftStore.getState().addRoute(KEY, "crud");
    expect(entry().draft.data).toHaveLength(1);
    expect(entry().draft.routes[2]?.bucket).toBe(entry().draft.data[0]?.id);
  });

  it("goes back to the route view when a route is picked", async () => {
    await load();
    useMockDraftStore.getState().show(KEY, "log");
    useMockDraftStore.getState().selectResponse(KEY, 3);
    useMockDraftStore.getState().select(KEY, 0);
    expect(entry()).toMatchObject({ view: "route", selected: 0, response: 0 });
  });

  it("records why a mock could not be read", async () => {
    vi.mocked(api.readMock).mockRejectedValue({ code: "invalid_input", message: "Bad file." });
    await load();
    expect(useMockDraftStore.getState().failures[KEY]).toBe("Bad file.");
  });
});
