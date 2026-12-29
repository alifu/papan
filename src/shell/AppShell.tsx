import { useEffect } from "react";
import { useCollectionsStore } from "../features/collections/collectionsStore";
import { HostApprovalDialog } from "../features/request/HostApprovalDialog";
import { useEnvStore } from "../features/environments/envStore";
import { useScratchStore } from "../features/scratch/scratchStore";
import { useJourneyStore } from "../features/journeys/journeyStore";
import { useMockStore } from "../features/mocks/mockStore";
import { useWebhookStore } from "../features/webhooks/webhookStore";
import { useNetworkStore } from "../features/network/networkStore";
import { ToastHost } from "../ui/Toast";
import { Rail } from "./Rail";
import { ShellDialogs } from "./ShellDialogs";
import { Sidebar } from "./Sidebar";
import { StatusBar } from "./StatusBar";
import { TabPanel } from "./TabPanel";
import { TabStrip } from "./TabStrip";
import { TitleBar } from "./TitleBar";
import {
  SIDEBAR_KEY_STEP,
  SIDEBAR_MAX_WIDTH,
  SIDEBAR_MIN_WIDTH,
  selectSidebarOpen,
  selectSidebarWidth,
  useLayoutStore,
} from "./layoutStore";
import { useNarrowWindow } from "./useNarrowWindow";
import { useShortcuts } from "./useShortcuts";
import { Splitter } from "../ui/Splitter";

export function AppShell() {
  useShortcuts();
  useNarrowWindow();
  useEffect(() => {
    void useCollectionsStore.getState().load();
    void useScratchStore.getState().load();
    void useNetworkStore.getState().loadProxyMode();
    const unlisten = useCollectionsStore.getState().subscribe();
    void useWebhookStore.getState().load();
    const unlistenEnv = useEnvStore.getState().subscribe();
    const unlistenWebhooks = useWebhookStore.getState().subscribe();
    const unlistenMocks = useMockStore.getState().subscribe();
    const unlistenJourneys = useJourneyStore.getState().subscribe();
    return () => {
      void unlisten.then((fn) => fn());
      void unlistenEnv.then((fn) => fn());
      void unlistenWebhooks.then((fn) => fn());
      void unlistenMocks.then((fn) => fn());
      void unlistenJourneys.then((fn) => fn());
    };
  }, []);
  const width = useLayoutStore(selectSidebarWidth);
  const open = useLayoutStore(selectSidebarOpen);
  const showTabs = useLayoutStore((s) => s.activeModule === "requests");
  const setWidth = useLayoutStore((s) => s.setSidebarWidth);
  const toggle = useLayoutStore((s) => s.toggleSidebar);

  const columns = open
    ? `var(--rail-width) ${width}px var(--splitter-size) 1fr`
    : "var(--rail-width) 1fr";

  return (
    <div className="shell">
      <TitleBar />
      <div className="shell-body" style={{ gridTemplateColumns: columns }}>
        <Rail />
        {open ? (
          <>
            <Sidebar />
            <Splitter
              value={width}
              min={SIDEBAR_MIN_WIDTH}
              max={SIDEBAR_MAX_WIDTH}
              step={SIDEBAR_KEY_STEP}
              label="Resize sidebar"
              onResize={setWidth}
              onToggle={toggle}
            />
          </>
        ) : null}
        <main className="workspace">
          {showTabs ? <TabStrip /> : null}
          <TabPanel />
        </main>
      </div>
      <StatusBar />
      <ShellDialogs />
      <HostApprovalDialog />
      <ToastHost />
    </div>
  );
}
