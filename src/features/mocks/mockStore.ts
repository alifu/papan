import { create } from "zustand";
import type { MockLogEntry, MockLogged, MockSummary } from "../../ipc/bindings";
import { toUserMessage } from "../../ipc/errors";
import { reportError } from "../../ui/toastStore";
import * as api from "./api";
import { portInUse } from "./mockState";

/** Entries kept per mock in the UI; matches the Rust ring. */
export const MAX_LOG_IN_UI = 500;

/** Live entries are applied together this often, so a request flood costs one update. */
export const LOG_FLUSH_MS = 100;

export const mockKey = (collectionId: string, file: string): string =>
  `${collectionId}/${file}`;

const omit = <T>(record: Readonly<Record<string, T>>, key: string): Record<string, T> =>
  Object.fromEntries(Object.entries(record).filter(([k]) => k !== key));

export interface MockState {
  readonly byCollection: Readonly<Record<string, readonly MockSummary[]>>;
  /** Newest last. */
  readonly logs: Readonly<Record<string, readonly MockLogEntry[]>>;
  /** Mocks being started, and why the last start of one failed, by `mockKey`. */
  readonly starting: Readonly<Record<string, boolean>>;
  readonly startErrors: Readonly<Record<string, string>>;
  /** Collections whose mocks, and mocks whose log, could not be read. */
  readonly listFailed: Readonly<Record<string, boolean>>;
  readonly logFailed: Readonly<Record<string, boolean>>;
  load: (collectionId: string) => Promise<void>;
  loadLog: (collectionId: string, file: string) => Promise<void>;
  clearLog: (collectionId: string, file: string) => Promise<void>;
  start: (collectionId: string, file: string) => Promise<boolean>;
  stop: (collectionId: string, file: string) => Promise<void>;
  remove: (collectionId: string, file: string) => Promise<boolean>;
  handleLogged: (event: MockLogged) => void;
  /** Applies the entries waiting for the next batch. */
  flushLogged: () => void;
  subscribe: () => Promise<() => void>;
}

export const useMockStore = create<MockState>()((set, get) => {
  const attempt = async <T>(call: () => Promise<T>): Promise<T | null> => {
    try {
      return await call();
    } catch (err) {
      reportError(err);
      return null;
    }
  };
  const pending = new Map<string, MockLogEntry[]>();
  let timer: ReturnType<typeof setTimeout> | null = null;
  return {
    byCollection: {},
    logs: {},
    listFailed: {},
    logFailed: {},
    starting: {},
    startErrors: {},
    load: async (collectionId) => {
      if (get().listFailed[collectionId]) set({ listFailed: { ...get().listFailed, [collectionId]: false } });
      const list = await attempt(() => api.listMocks(collectionId));
      if (list === null) set({ listFailed: { ...get().listFailed, [collectionId]: true } });
      else if (list)
        set({ byCollection: { ...get().byCollection, [collectionId]: list } });
    },
    loadLog: async (collectionId, file) => {
      const key = mockKey(collectionId, file);
      if (get().logFailed[key]) set({ logFailed: { ...get().logFailed, [key]: false } });
      const entries = await attempt(() => api.mockLog(collectionId, file));
      if (entries === null) set({ logFailed: { ...get().logFailed, [key]: true } });
      else if (entries)
        set({
          logs: { ...get().logs, [mockKey(collectionId, file)]: entries },
        });
    },
    clearLog: async (collectionId, file) => {
      if (
        (await attempt(() => api.clearMockLog(collectionId, file))) !== null
      ) {
        set({ logs: { ...get().logs, [mockKey(collectionId, file)]: [] } });
      }
    },
    start: async (collectionId, file) => {
      const key = mockKey(collectionId, file);
      set({ starting: { ...get().starting, [key]: true }, startErrors: omit(get().startErrors, key) });
      let started = false;
      try {
        await api.startMock(collectionId, file);
        started = true;
      } catch (err) {
        const message = toUserMessage(err);
        set({ startErrors: { ...get().startErrors, [key]: message } });
        // A taken port is explained on the card and in the tab; anything else also gets a toast.
        if (portInUse(message) === null) reportError(err);
      }
      await get().load(collectionId);
      set({ starting: omit(get().starting, key) });
      return started;
    },
    stop: async (collectionId, file) => {
      set({ startErrors: omit(get().startErrors, mockKey(collectionId, file)) });
      await attempt(() => api.stopMock(collectionId, file));
      await get().load(collectionId);
    },
    remove: async (collectionId, file) => {
      // The command resolves `null` on success, so success is its own marker.
      const done = await attempt(async () => {
        await api.deleteMock(collectionId, file);
        return true;
      });
      await get().load(collectionId);
      return done === true;
    },
    handleLogged: ({ collection_id, file, entry }) => {
      const key = mockKey(collection_id, file);
      pending.set(
        key,
        [...(pending.get(key) ?? []), entry].slice(-MAX_LOG_IN_UI),
      );
      timer ??= setTimeout(() => get().flushLogged(), LOG_FLUSH_MS);
    },
    flushLogged: () => {
      if (timer) clearTimeout(timer);
      timer = null;
      if (pending.size === 0) return;
      const logs = { ...get().logs };
      for (const [key, entries] of pending) {
        logs[key] = [...(logs[key] ?? []), ...entries].slice(-MAX_LOG_IN_UI);
      }
      pending.clear();
      set({ logs });
    },
    subscribe: () => api.subscribeLogged((event) => get().handleLogged(event)),
  };
});
