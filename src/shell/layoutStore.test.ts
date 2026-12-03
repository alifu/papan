import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { installMemoryStorage } from "../ui/memoryStorage";
import {
  LAYOUT_STORAGE_KEY,
  SIDEBAR_DEFAULT_WIDTH,
  SIDEBAR_MAX_WIDTH,
  SIDEBAR_MIN_WIDTH,
  clampSidebarWidth,
  loadLayout,
  selectSidebarOpen,
  selectSidebarWidth,
  useLayoutStore,
} from "./layoutStore";

describe("layoutStore", () => {
  let storage: Storage;

  beforeEach(() => {
    storage = installMemoryStorage();
    useLayoutStore.setState(useLayoutStore.getInitialState(), true);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  const state = () => useLayoutStore.getState();
  const open = () => selectSidebarOpen(state());
  const persisted = () => JSON.parse(storage.getItem(LAYOUT_STORAGE_KEY) ?? "null");

  it("starts in the requests module with an open sidebar and closed groups", () => {
    expect(state().activeModule).toBe("requests");
    expect(selectSidebarWidth(state())).toBe(SIDEBAR_DEFAULT_WIDTH);
    expect(open()).toBe(true);
    expect(state().openGroups).toEqual([]);
  });

  it.each([
    [50, SIDEBAR_MIN_WIDTH],
    [9999, SIDEBAR_MAX_WIDTH],
    [Number.NaN, SIDEBAR_DEFAULT_WIDTH],
    [300.6, 301],
  ])("clampSidebarWidth(%s) is %s", (input, expected) => {
    expect(clampSidebarWidth(input)).toBe(expected);
  });

  it("remembers the sidebar width per module", () => {
    state().setSidebarWidth(300);
    state().setActiveModule("mocks");
    expect(selectSidebarWidth(state())).toBe(SIDEBAR_DEFAULT_WIDTH);
    state().setSidebarWidth(10);
    expect(persisted().sidebarWidths).toMatchObject({ requests: 300, mocks: SIDEBAR_MIN_WIDTH });
    state().setActiveModule("requests");
    expect(selectSidebarWidth(state())).toBe(300);
  });

  it("toggleSidebar flips and persists", () => {
    state().toggleSidebar();
    expect(open()).toBe(false);
    expect(persisted().sidebarCollapsed).toBe(true);
    state().toggleSidebar();
    expect(open()).toBe(true);
  });

  it("collapses in a narrow window, and the toggle reopens it without changing the saved choice", () => {
    state().setNarrow(true);
    expect(open()).toBe(false);
    state().toggleSidebar();
    expect(open()).toBe(true);
    expect(state().sidebarCollapsed).toBe(false);
    state().setNarrow(false);
    state().setNarrow(true);
    expect(open()).toBe(false);
  });

  it("toggleGroup opens and closes a sidebar group and persists it", () => {
    state().toggleGroup("history");
    expect(persisted().openGroups).toEqual(["history"]);
    state().toggleGroup("history");
    expect(state().openGroups).toEqual([]);
  });

  it("loadLayout reads a valid snapshot and clamps widths", () => {
    const saved = {
      sidebarWidths: { requests: 9000, mocks: 1, journeys: 300, webhooks: 280 },
      sidebarCollapsed: true,
      activeModule: "journeys",
      openGroups: ["scratch"],
    };
    storage.setItem(LAYOUT_STORAGE_KEY, JSON.stringify(saved));
    expect(loadLayout()).toEqual({
      ...saved,
      sidebarWidths: { requests: SIDEBAR_MAX_WIDTH, mocks: SIDEBAR_MIN_WIDTH, journeys: 300, webhooks: 280 },
    });
  });

  it.each([["{not json"], [JSON.stringify({ sidebarWidth: 260, activeSection: "mocks" })]])(
    "loadLayout falls back to defaults for %s",
    (raw) => {
      storage.setItem(LAYOUT_STORAGE_KEY, raw);
      expect(loadLayout().activeModule).toBe("requests");
    },
  );
});
