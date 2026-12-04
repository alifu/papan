import { create } from "zustand";
import { toUserMessage } from "../../ipc/errors";
import * as api from "./api";
import { newBucket, newDataRoute, newRoute, newWsRoute, normalizeMock, type MEnv, type MRoute } from "./mockModel";
import { mockKey } from "./mockStore";

export type MockView = "route" | "data" | "settings" | "log";
export type RouteKind = "http" | "crud" | "ws";

export interface DraftEntry {
  readonly draft: MEnv;
  readonly saved: MEnv;
  /** Index of the selected route, and of the response shown within it. */
  readonly selected: number;
  readonly response: number;
  readonly view: MockView;
}

export const isDirty = (entry: DraftEntry): boolean => JSON.stringify(entry.draft) !== JSON.stringify(entry.saved);

function withRoute(draft: MEnv, kind: RouteKind): MEnv {
  if (kind !== "crud") {
    const route: MRoute = kind === "ws" ? newWsRoute() : newRoute();
    return { ...draft, routes: [...draft.routes, route] };
  }
  const data = draft.data.length === 0 ? [newBucket("users")] : draft.data;
  return { ...draft, data, routes: [...draft.routes, newDataRoute(data[0]!.id)] };
}

export interface MockDraftState {
  /** Open mocks by `mockKey`. Shared by the tab and the sidebar. */
  readonly entries: Readonly<Record<string, DraftEntry>>;
  /** Why a mock could not be read. */
  readonly failures: Readonly<Record<string, string>>;
  /** Reads the file, unless the draft has unsaved edits. */
  load: (collectionId: string, file: string) => Promise<void>;
  edit: (key: string, draft: MEnv) => void;
  markSaved: (key: string, saved: MEnv) => void;
  select: (key: string, route: number) => void;
  selectResponse: (key: string, response: number) => void;
  show: (key: string, view: MockView) => void;
  addRoute: (key: string, kind: RouteKind) => void;
  removeRoute: (key: string, index: number) => void;
  drop: (key: string) => void;
}

const without = <T>(record: Readonly<Record<string, T>>, key: string): Record<string, T> =>
  Object.fromEntries(Object.entries(record).filter(([k]) => k !== key));

export const useMockDraftStore = create<MockDraftState>()((set, get) => {
  const update = (key: string, change: (entry: DraftEntry) => Partial<DraftEntry>) => {
    const entry = get().entries[key];
    if (entry) set({ entries: { ...get().entries, [key]: { ...entry, ...change(entry) } } });
  };
  return {
    entries: {},
    failures: {},
    load: async (collectionId, file) => {
      const key = mockKey(collectionId, file);
      const before = get().entries[key];
      if (before && isDirty(before)) return;
      set({ failures: without(get().failures, key) });
      try {
        const mock = normalizeMock(await api.readMock(collectionId, file));
        const current = get().entries[key];
        if (current && isDirty(current)) return; // edited while reading
        const place = current ?? { selected: 0, response: 0, view: "route" as const };
        const entry = { ...place, draft: mock, saved: mock };
        set({ entries: { ...get().entries, [key]: entry } });
      } catch (err) {
        set({ failures: { ...get().failures, [key]: toUserMessage(err) } });
      }
    },
    edit: (key, draft) => update(key, () => ({ draft })),
    markSaved: (key, saved) => update(key, () => ({ saved })),
    select: (key, selected) => update(key, () => ({ selected, response: 0, view: "route" })),
    selectResponse: (key, response) => update(key, () => ({ response })),
    show: (key, view) => update(key, () => ({ view })),
    addRoute: (key, kind) =>
      update(key, ({ draft }) => ({ draft: withRoute(draft, kind), selected: draft.routes.length, response: 0, view: "route" })),
    removeRoute: (key, index) =>
      update(key, ({ draft }) => ({
        draft: { ...draft, routes: draft.routes.filter((_, i) => i !== index) },
        selected: Math.max(0, index - 1),
        response: 0,
      })),
    drop: (key) => set({ entries: without(get().entries, key), failures: without(get().failures, key) }),
  };
});
