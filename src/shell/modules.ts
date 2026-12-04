import type { IconName } from "../ui/icons";
import type { Module } from "./layoutStore";

export interface ModuleMeta {
  /** Rail button name. */
  readonly label: string;
  readonly sidebarTitle: string;
  readonly icon: IconName;
  /** Shown in the main area when nothing of this module is open. */
  readonly emptyText: string;
}

export const MODULE_META: Readonly<Record<Module, ModuleMeta>> = {
  requests: { label: "Requests", sidebarTitle: "Collections", icon: "send", emptyText: "No request open" },
  mocks: { label: "Mocks", sidebarTitle: "Mock servers", icon: "mock", emptyText: "Select a mock server in the sidebar." },
  journeys: { label: "Journeys", sidebarTitle: "Journeys", icon: "journey", emptyText: "Select a journey in the sidebar." },
  webhooks: { label: "Webhooks", sidebarTitle: "Listeners", icon: "webhook", emptyText: "Select a listener in the sidebar." },
};
