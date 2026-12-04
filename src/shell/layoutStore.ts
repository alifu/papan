import { create } from "zustand";
import { z } from "zod";
import { readStored, writeStored } from "../ui/safeStorage";

export const MODULES = ["requests", "mocks", "journeys", "webhooks"] as const;
export type Module = (typeof MODULES)[number];
export const SIDEBAR_GROUPS = ["scratch", "history"] as const;
export type SidebarGroup = (typeof SIDEBAR_GROUPS)[number];

export const SIDEBAR_MIN_WIDTH = 220;
export const SIDEBAR_MAX_WIDTH = 400;
export const SIDEBAR_DEFAULT_WIDTH = 272;
export const SIDEBAR_KEY_STEP = 16;
export const LAYOUT_STORAGE_KEY = "papan.layout";

export interface LayoutSnapshot {
  readonly sidebarWidths: Readonly<Record<Module, number>>;
  readonly sidebarCollapsed: boolean;
  readonly activeModule: Module;
  readonly openGroups: readonly SidebarGroup[];
}

export interface LayoutState extends LayoutSnapshot {
  /** The window is too narrow to keep the sidebar open by default. */
  readonly narrow: boolean;
  /** The user reopened the sidebar in a narrow window. Not saved. */
  readonly narrowOpen: boolean;
  /** Sets the width of the active module's sidebar. */
  setSidebarWidth: (width: number) => void;
  toggleSidebar: () => void;
  setNarrow: (narrow: boolean) => void;
  setActiveModule: (module: Module) => void;
  toggleGroup: (group: SidebarGroup) => void;
}

const DEFAULT_LAYOUT: LayoutSnapshot = {
  sidebarWidths: {
    requests: SIDEBAR_DEFAULT_WIDTH,
    mocks: SIDEBAR_DEFAULT_WIDTH,
    journeys: SIDEBAR_DEFAULT_WIDTH,
    webhooks: SIDEBAR_DEFAULT_WIDTH,
  },
  sidebarCollapsed: false,
  activeModule: "requests",
  openGroups: [],
};

const width = z.number().finite();
const layoutSchema = z.object({
  sidebarWidths: z.object({ requests: width, mocks: width, journeys: width, webhooks: width }),
  sidebarCollapsed: z.boolean(),
  activeModule: z.enum(MODULES),
  openGroups: z.array(z.enum(SIDEBAR_GROUPS)),
});

export function clampSidebarWidth(value: number): number {
  if (Number.isNaN(value)) return SIDEBAR_DEFAULT_WIDTH;
  return Math.min(SIDEBAR_MAX_WIDTH, Math.max(SIDEBAR_MIN_WIDTH, Math.round(value)));
}

export function loadLayout(): LayoutSnapshot {
  const raw = readStored(LAYOUT_STORAGE_KEY);
  if (raw === null) return DEFAULT_LAYOUT;
  try {
    const parsed = layoutSchema.safeParse(JSON.parse(raw));
    if (!parsed.success) return DEFAULT_LAYOUT;
    const widths = parsed.data.sidebarWidths;
    return {
      ...parsed.data,
      sidebarWidths: {
        requests: clampSidebarWidth(widths.requests),
        mocks: clampSidebarWidth(widths.mocks),
        journeys: clampSidebarWidth(widths.journeys),
        webhooks: clampSidebarWidth(widths.webhooks),
      },
    };
  } catch {
    return DEFAULT_LAYOUT;
  }
}

function snapshotOf(state: LayoutSnapshot): LayoutSnapshot {
  const { sidebarWidths, sidebarCollapsed, activeModule, openGroups } = state;
  return { sidebarWidths, sidebarCollapsed, activeModule, openGroups };
}

export const selectSidebarWidth = (state: LayoutState): number => state.sidebarWidths[state.activeModule];
export const selectSidebarOpen = (state: LayoutState): boolean =>
  state.narrow ? state.narrowOpen : !state.sidebarCollapsed;

export const useLayoutStore = create<LayoutState>()((set, get) => {
  const update = (patch: Partial<LayoutSnapshot>): void => {
    const next = { ...snapshotOf(get()), ...patch };
    writeStored(LAYOUT_STORAGE_KEY, JSON.stringify(next));
    set(next);
  };
  return {
    ...loadLayout(),
    narrow: false,
    narrowOpen: false,
    setSidebarWidth: (value) => {
      const { sidebarWidths, activeModule } = get();
      update({ sidebarWidths: { ...sidebarWidths, [activeModule]: clampSidebarWidth(value) } });
    },
    toggleSidebar: () => {
      const { narrow, narrowOpen, sidebarCollapsed } = get();
      if (narrow) set({ narrowOpen: !narrowOpen });
      else update({ sidebarCollapsed: !sidebarCollapsed });
    },
    setNarrow: (narrow) => {
      if (narrow !== get().narrow) set({ narrow, narrowOpen: false });
    },
    setActiveModule: (activeModule) => update({ activeModule }),
    toggleGroup: (group) => {
      const { openGroups } = get();
      update({
        openGroups: openGroups.includes(group) ? openGroups.filter((g) => g !== group) : [...openGroups, group],
      });
    },
  };
});
