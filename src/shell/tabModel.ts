import type { RequestLocation } from "../features/locations";
import type { Module } from "./layoutStore";

export type TabKind = "welcome" | "request" | "webhook" | "mock" | "journey";
export interface Tab {
  readonly id: string;
  readonly kind: TabKind;
  readonly title: string;
  readonly location?: RequestLocation;
  /** Set on `webhook` tabs: the listener the tab shows. */
  readonly webhookId?: string;
  /** Set on `mock` tabs: the mock file the tab designs. */
  readonly mock?: { readonly collectionId: string; readonly file: string };
  /** Set on `journey` tabs: the journey file the tab edits. */
  readonly journey?: { readonly collectionId: string; readonly file: string };
}

export type LastTabs = Readonly<Partial<Record<Module, string>>>;

export const WELCOME_TAB: Tab = { id: "welcome", kind: "welcome", title: "Welcome" };

const KIND_MODULE: Readonly<Record<TabKind, Module>> = {
  welcome: "requests",
  request: "requests",
  mock: "mocks",
  journey: "journeys",
  webhook: "webhooks",
};

export const moduleOf = (tab: Tab): Module => KIND_MODULE[tab.kind];

/** The tab to show for `module`: the one last used there, else its last tab, else none. */
export function tabForModule(tabs: readonly Tab[], lastTabs: LastTabs, module: Module): string | null {
  const own = tabs.filter((t) => moduleOf(t) === module);
  const last = own.find((t) => t.id === lastTabs[module]);
  return (last ?? own[own.length - 1])?.id ?? null;
}
