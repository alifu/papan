import type { ReactNode } from "react";
import { CollectionsPanel } from "../features/collections/CollectionsPanel";
import { HistoryPanel } from "../features/history/HistoryPanel";
import { JourneysPanel } from "../features/journeys/JourneysPanel";
import { MocksPanel } from "../features/mocks/MocksPanel";
import { ScratchPanel } from "../features/scratch/ScratchPanel";
import { WebhooksPanel } from "../features/webhooks/WebhooksPanel";
import { Button } from "../ui/Button";
import { TreeGroup, type TreeGroupProps } from "../ui/TreeGroup";
import { useDialogsStore } from "./dialogsStore";
import { useLayoutStore, type Module, type SidebarGroup } from "./layoutStore";
import { MODULE_META } from "./modules";

function Group({ group, ...props }: Omit<TreeGroupProps, "open" | "onToggle"> & { readonly group: SidebarGroup }) {
  const open = useLayoutStore((s) => s.openGroups.includes(group));
  const toggle = useLayoutStore((s) => s.toggleGroup);
  return <TreeGroup {...props} open={open} onToggle={() => toggle(group)} />;
}

function RequestsSidebar() {
  const showDialog = useDialogsStore((s) => s.show);
  return (
    <>
      <div className="sidebar-scroll">
        <Group group="scratch" label="Scratch" icon="note">
          <ScratchPanel />
        </Group>
        <Group group="history" label="History" icon="history">
          <HistoryPanel />
        </Group>
        <CollectionsPanel />
      </div>
      <div className="sidebar-footer">
        <Button icon="download" label="Import Postman collection" onClick={() => showDialog("import-postman")} />
      </div>
    </>
  );
}

const SIDEBARS: Readonly<Record<Module, () => ReactNode>> = {
  requests: () => <RequestsSidebar />,
  mocks: () => <div className="sidebar-scroll"><MocksPanel /></div>,
  journeys: () => <div className="sidebar-scroll"><JourneysPanel /></div>,
  webhooks: () => <div className="sidebar-scroll"><WebhooksPanel /></div>,
};

export function Sidebar() {
  const activeModule = useLayoutStore((s) => s.activeModule);
  return (
    <nav aria-label="Navigation" className="sidebar">
      <h2 className="sidebar-title">{MODULE_META[activeModule].sidebarTitle}</h2>
      {SIDEBARS[activeModule]()}
    </nav>
  );
}
