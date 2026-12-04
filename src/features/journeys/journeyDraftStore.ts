import { create } from "zustand";
import { toUserMessage } from "../../ipc/errors";
import * as api from "./api";
import type { PickedItem } from "./flowMap";
import { addNode, type Journey, type NodeType } from "./journeyModel";
import { journeyKey } from "./journeyStore";

export type JourneyPanelView = "edit" | "run";

export interface JourneyDraft {
  readonly draft: Journey;
  readonly saved: Journey;
  readonly selection: PickedItem | null;
  readonly view: JourneyPanelView;
}

export const isDirty = (entry: JourneyDraft): boolean => JSON.stringify(entry.draft) !== JSON.stringify(entry.saved);

const NEW_NODE_STEP = 40;
const NEW_NODE_SLOTS = 8;
const NEW_NODE_ORIGIN = { x: 220, y: 120 };

export interface JourneyDraftState {
  /** Open journeys by `journeyKey`. Shared by the tab and the sidebar. */
  readonly entries: Readonly<Record<string, JourneyDraft>>;
  /** Why a journey could not be read. */
  readonly failures: Readonly<Record<string, string>>;
  /** Reads the file, unless the draft has unsaved edits. */
  load: (collectionId: string, file: string) => Promise<void>;
  edit: (key: string, draft: Journey) => void;
  markSaved: (key: string, saved: Journey) => void;
  select: (key: string, selection: PickedItem | null) => void;
  show: (key: string, view: JourneyPanelView) => void;
  add: (key: string, type: NodeType) => void;
  drop: (key: string) => void;
}

const without = <T>(record: Readonly<Record<string, T>>, key: string): Record<string, T> =>
  Object.fromEntries(Object.entries(record).filter(([k]) => k !== key));

export const useJourneyDraftStore = create<JourneyDraftState>()((set, get) => {
  const update = (key: string, change: (entry: JourneyDraft) => Partial<JourneyDraft>) => {
    const entry = get().entries[key];
    if (entry) set({ entries: { ...get().entries, [key]: { ...entry, ...change(entry) } } });
  };
  return {
    entries: {},
    failures: {},
    load: async (collectionId, file) => {
      const key = journeyKey(collectionId, file);
      const before = get().entries[key];
      if (before && isDirty(before)) return;
      set({ failures: without(get().failures, key) });
      try {
        const journey = await api.readJourney(collectionId, file);
        const current = get().entries[key];
        if (current && isDirty(current)) return; // edited while reading
        const place = current ?? { selection: null, view: "edit" as const };
        set({ entries: { ...get().entries, [key]: { ...place, draft: journey, saved: journey } } });
      } catch (err) {
        set({ failures: { ...get().failures, [key]: toUserMessage(err) } });
      }
    },
    edit: (key, draft) => update(key, () => ({ draft })),
    markSaved: (key, saved) => update(key, () => ({ saved })),
    select: (key, selection) => update(key, () => ({ selection })),
    show: (key, view) => update(key, () => ({ view })),
    add: (key, type) =>
      update(key, ({ draft }) => {
        const offset = ((draft.nodes?.length ?? 0) % NEW_NODE_SLOTS) * NEW_NODE_STEP;
        return { draft: addNode(draft, type, { x: NEW_NODE_ORIGIN.x + offset, y: NEW_NODE_ORIGIN.y + offset }) };
      }),
    drop: (key) => set({ entries: without(get().entries, key), failures: without(get().failures, key) }),
  };
});
