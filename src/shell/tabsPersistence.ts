import { z } from "zod";
import { readStored, writeStored } from "../ui/safeStorage";
import { MODULES, type Module } from "./layoutStore";
import { tabForModule, type LastTabs, type Tab } from "./tabModel";

export const TABS_STORAGE_KEY = "papan.tabs";

export interface TabsSnapshot {
  readonly tabs: readonly Tab[];
  readonly activeTabId: string | null;
  readonly nextTabNumber: number;
  readonly lastTabs: LastTabs;
}

const location = z.discriminatedUnion("scope", [
  z.object({ scope: z.literal("scratch"), id: z.string() }),
  z.object({ scope: z.literal("collection"), collection_id: z.string(), path: z.string() }),
]);
const file = z.object({ collectionId: z.string(), file: z.string() });
const tab = z.object({
  id: z.string(),
  kind: z.enum(["welcome", "request", "webhook", "mock", "journey"]),
  title: z.string(),
  location: location.optional(),
  webhookId: z.string().optional(),
  mock: file.optional(),
  journey: file.optional(),
});
const snapshot = z.object({
  tabs: z.array(tab),
  nextTabNumber: z.number().int().positive(),
  lastTabs: z.partialRecord(z.enum(MODULES), z.string()),
});

/** The tabs saved by the last session, showing the one that belongs to `module`; null when there are none. */
export function loadTabs(module: Module): TabsSnapshot | null {
  const raw = readStored(TABS_STORAGE_KEY);
  if (raw === null) return null;
  try {
    const parsed = snapshot.safeParse(JSON.parse(raw));
    if (!parsed.success) return null;
    return { ...parsed.data, activeTabId: tabForModule(parsed.data.tabs, parsed.data.lastTabs, module) };
  } catch {
    return null;
  }
}

/** Saves which tabs are open. Unsaved request edits are not part of this. */
export function saveTabs({ tabs, nextTabNumber, lastTabs }: TabsSnapshot): void {
  writeStored(TABS_STORAGE_KEY, JSON.stringify({ tabs, nextTabNumber, lastTabs }));
}
