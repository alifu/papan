import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { installMemoryStorage } from "../ui/memoryStorage";
import { collectionLocation } from "../features/locations";
import { useLayoutStore } from "./layoutStore";
import { TABS_STORAGE_KEY, loadTabs } from "./tabsPersistence";
import { WELCOME_TAB, useTabsStore } from "./tabsStore";

vi.mock("../features/scratch/api", () => ({ createScratch: vi.fn() }));

const state = () => useTabsStore.getState();
const loc = (path: string) => collectionLocation("c1", path);

describe("modules and tabs", () => {
  let storage: Storage;

  beforeEach(() => {
    storage = installMemoryStorage();
    useLayoutStore.setState(useLayoutStore.getInitialState(), true);
    useTabsStore.setState(useTabsStore.getInitialState(), true);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("switches module when a tab of another module is opened", () => {
    state().openMock("c1", "a.mock.yaml", "A");
    expect(useLayoutStore.getState().activeModule).toBe("mocks");
    state().openRequest(loc("a.http.yaml"), "A");
    expect(useLayoutStore.getState().activeModule).toBe("requests");
  });

  it("showModule returns to the tab last used in that module, or none", () => {
    const first = state().openRequest(loc("a.http.yaml"), "A");
    state().openRequest(loc("b.http.yaml"), "B");
    state().activateTab(first);
    state().showModule("journeys");
    expect(state().activeTabId).toBeNull();
    expect(useLayoutStore.getState().activeModule).toBe("journeys");
    state().showModule("requests");
    expect(state().activeTabId).toBe(first);
  });

  it("closing a tab never jumps to another module", () => {
    const mock = state().openMock("c1", "a.mock.yaml", "A");
    state().discardTab(mock);
    expect(state().activeTabId).toBeNull();
    expect(useLayoutStore.getState().activeModule).toBe("mocks");
  });

  it("saves open tabs and restores them", () => {
    state().openRequest(loc("a.http.yaml"), "A");
    state().openWebhook("w1", "Hook");
    const restored = loadTabs("webhooks");
    expect(restored?.tabs.map((t) => t.title)).toEqual(["Welcome", "A", "Hook"]);
    expect(restored?.activeTabId).toBe("tab-2");
    expect(restored?.nextTabNumber).toBe(3);
  });

  it("restores the tab belonging to the saved module", () => {
    state().openRequest(loc("a.http.yaml"), "A");
    state().openWebhook("w1", "Hook");
    expect(loadTabs("requests")?.activeTabId).toBe("tab-1");
    expect(loadTabs("mocks")?.activeTabId).toBeNull();
  });

  it.each([["{nope"], [JSON.stringify({ tabs: [{ id: 1 }] })]])("ignores damaged storage: %s", (raw) => {
    storage.setItem(TABS_STORAGE_KEY, raw);
    expect(loadTabs("requests")).toBeNull();
    expect(state().tabs).toEqual([WELCOME_TAB]);
  });
});
