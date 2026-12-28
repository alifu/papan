import { create } from "zustand";
import type {
  AppError,
  RequestContent,
  RequestDoc,
  RequestLocation,
  ResponseMeta,
  ScriptReport,
} from "../../ipc/bindings";
import { isAppError, isConflict } from "../../ipc/errors";
import { reportError, showToast } from "../../ui/toastStore";
import { readRequest, writeRequest } from "../collections/api";
import { runsSubscription } from "../graphql/operations";
import * as api from "./api";
import { useOAuthStore } from "./oauthStore";
import { equalContent } from "./content";
import { applyRowsEdit, applyUrlEdit, rowsFromContent, type ParamRow } from "./params";
import { withoutDroppedSecrets } from "./typedSecrets";

export interface TabRequest {
  /** The disk copy; while there is a draft, the one it was based on. */
  readonly doc: RequestDoc | null;
  /** A newer disk copy seen while there was a draft. */
  readonly incoming: RequestDoc | null;
  /** The last save found the disk copy changed; the user has to choose. */
  readonly conflict: boolean;
  /** Unsaved content; `null` when equal to `doc.content` (so `dirty = draft !== null`). */
  readonly draft: RequestContent | null;
  readonly missing: boolean;
  readonly sending: boolean;
  /** When the last send started. */
  readonly sentAt: number | null;
  readonly requestId: string | null;
  readonly response: ResponseMeta | null;
  readonly error: AppError | null;
  /** Script reports of the last send (pre-request first); cleared on a new send or failure. */
  readonly scripts: readonly ScriptReport[];
  /** Scripts the last send skipped because they are not approved. */
  readonly notices: readonly string[];
  /** Session-only view of the params table (keeps disabled rows in place). */
  readonly paramRows: readonly ParamRow[];
}

export interface RequestState {
  readonly byTab: Readonly<Record<string, TabRequest>>;
  load: (tabId: string, location: RequestLocation) => Promise<void>;
  /** Replaces the draft with `update(current content)`. */
  edit: (tabId: string, update: (content: RequestContent) => RequestContent) => void;
  editUrl: (tabId: string, url: string) => void;
  editParams: (tabId: string, rows: readonly ParamRow[]) => void;
  save: (tabId: string, location: RequestLocation) => Promise<void>;
  /** Saves the draft over the changed disk copy. */
  keepMine: (tabId: string, location: RequestLocation) => Promise<void>;
  /** Drops the draft and reads the disk copy. */
  loadTheirs: (tabId: string, location: RequestLocation) => Promise<void>;
  dismissConflict: (tabId: string) => void;
  send: (tabId: string, location: RequestLocation) => Promise<void>;
  cancel: (tabId: string) => void;
  /** Forgets the tab's state and cancels its in-flight request. */
  drop: (tabId: string) => void;
}

const EMPTY_TAB: TabRequest = {
  doc: null,
  incoming: null,
  conflict: false,
  draft: null,
  missing: false,
  sending: false,
  sentAt: null,
  requestId: null,
  response: null,
  error: null,
  scripts: [],
  notices: [],
  paramRows: [],
};

const SECRETS_DROPPED_TEXT =
  "The address, a script or the TLS check of this request changed outside Papan, so the secret you typed was removed.";
const INTERNAL_ERROR: AppError = { code: "internal", message: "Something went wrong. Please try again.", detail: null };

export const currentContent = (tab: TabRequest | undefined): RequestContent | null =>
  tab?.draft ?? tab?.doc?.content ?? null;

export const isDirty = (tabId: string): boolean =>
  useRequestStore.getState().byTab[tabId]?.draft != null;

export const useRequestStore = create<RequestState>()((set, get) => {
  const tabOf = (tabId: string): TabRequest => get().byTab[tabId] ?? EMPTY_TAB;
  const patch = (tabId: string, change: Partial<TabRequest>) =>
    set((state) => ({ byTab: { ...state.byTab, [tabId]: { ...(state.byTab[tabId] ?? EMPTY_TAB), ...change } } }));

  const withDraft = (tabId: string, next: RequestContent, extra: Partial<TabRequest> = {}) => {
    const { doc, incoming } = tabOf(tabId);
    if (!doc) return;
    if (!equalContent(next, doc.content)) return patch(tabId, { ...extra, draft: next });
    // Nothing left to protect: show the newer copy, if one arrived meanwhile.
    patch(tabId, { ...extra, draft: null, ...(incoming ? adopted(incoming) : {}) });
  };

  const adopted = (doc: RequestDoc): Partial<TabRequest> => ({
    doc,
    incoming: null,
    paramRows: rowsFromContent(doc.content.url, doc.content.disabled_params),
  });

  const write = async (tabId: string, location: RequestLocation, overwrite: boolean) => {
    const { doc, draft } = tabOf(tabId);
    patch(tabId, { conflict: false });
    if (!doc || draft === null) return;
    try {
      await writeRequest(location, draft, overwrite ? null : doc.content);
      const latest = tabOf(tabId);
      const stillSame = latest.draft !== null && equalContent(latest.draft, draft);
      patch(tabId, { doc: { ...doc, content: draft }, incoming: null, draft: stillSame ? null : latest.draft });
    } catch (err) {
      if (isConflict(err)) patch(tabId, { conflict: true });
      else reportError(err);
    }
  };

  return {
    byTab: {},
    load: async (tabId, location) => {
      try {
        const doc = await readRequest(location);
        const tab = tabOf(tabId);
        const base = tab.doc?.content;
        const cleaned = base && withoutDroppedSecrets(base, base, doc.content);
        if (cleaned !== base) showToast({ kind: "info", message: SECRETS_DROPPED_TEXT });
        if (tab.draft === null || !base || !cleaned) return patch(tabId, { ...adopted(doc), missing: false });
        patch(tabId, {
          doc: { name: doc.name, content: cleaned },
          draft: withoutDroppedSecrets(tab.draft, base, doc.content),
          incoming: doc,
          missing: false,
        });
      } catch (err) {
        if (isAppError(err) && err.code === "not_found") patch(tabId, { missing: true });
        else reportError(err);
      }
    },
    edit: (tabId, update) => {
      const current = currentContent(get().byTab[tabId]);
      if (current) withDraft(tabId, update(current));
    },
    editUrl: (tabId, url) => {
      const current = currentContent(get().byTab[tabId]);
      if (!current) return;
      withDraft(tabId, { ...current, url }, { paramRows: applyUrlEdit(tabOf(tabId).paramRows, url) });
    },
    editParams: (tabId, rows) => {
      const current = currentContent(get().byTab[tabId]);
      if (!current) return;
      const { url, disabled_params } = applyRowsEdit(current.url, rows);
      withDraft(tabId, { ...current, url, disabled_params: [...disabled_params] }, { paramRows: rows });
    },
    save: (tabId, location) => write(tabId, location, false),
    keepMine: (tabId, location) => write(tabId, location, true),
    loadTheirs: async (tabId, location) => {
      patch(tabId, { conflict: false, draft: null });
      await get().load(tabId, location);
    },
    dismissConflict: (tabId) => patch(tabId, { conflict: false }),
    send: async (tabId, location) => {
      const content = currentContent(get().byTab[tabId]);
      if (!content || tabOf(tabId).sending || runsSubscription(content)) return;
      const requestId = crypto.randomUUID();
      patch(tabId, { sending: true, sentAt: Date.now(), requestId, error: null, scripts: [], notices: [] });
      const superseded = () => tabOf(tabId).requestId !== requestId;
      try {
        const outcome = await api.sendRequestOutcome(requestId, location, content);
        if (superseded()) return;
        const { meta, scripts, error } = outcome;
        // An error next to a response is about a request of a script: the response stays.
        const notices = meta && error ? [...outcome.notices, error.message] : outcome.notices;
        patch(tabId, { response: meta, scripts, notices, error: meta ? null : error, sending: false });
      } catch (err) {
        if (superseded()) return;
        patch(tabId, { sending: false, response: null, scripts: [], error: isAppError(err) ? err : INTERNAL_ERROR });
        // The backend dropped a typed secret this tab still holds.
        if (isConflict(err)) await get().load(tabId, location);
      }
    },
    cancel: (tabId) => {
      const { requestId, sending } = tabOf(tabId);
      if (requestId && sending) void api.cancelRequest(requestId).catch(reportError);
    },
    drop: (tabId) => {
      get().cancel(tabId);
      useOAuthStore.getState().drop(tabId);
      set((state) => {
        const rest = { ...state.byTab };
        delete rest[tabId];
        return { byTab: rest };
      });
    },
  };
});
