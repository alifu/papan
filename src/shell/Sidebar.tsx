import type { ReactNode } from "react";
import { CollectionsPanel } from "../features/collections/CollectionsPanel";
import { HistoryPanel } from "../features/history/HistoryPanel";
import { JourneysPanel } from "../features/journeys/JourneysPanel";
import { MocksPanel } from "../features/mocks/MocksPanel";
import { ScratchPanel } from "../features/scratch/ScratchPanel";
import { WebhooksPanel } from "../features/webhooks/WebhooksPanel";
import { Button } from "../ui/Button";
import { Icon, type IconName } from "../ui/icons";
import { useDialogsStore } from "./dialogsStore";
import { useLayoutStore, type Module, type SidebarGroup } from "./layoutStore";
import { MODULE_META } from "./modules";

interface GroupProps {
  readonly group: SidebarGroup;
  readonly label: string;
  readonly icon: IconName;
  readonly children: ReactNode;
}

function Group({ group, label, icon, children }: GroupProps) {
  const open = useLayoutStore((s) => s.openGroups.includes(group));
  const toggle = useLayoutStore((s) => s.toggleGroup);
  const buttonId = `sidebar-group-${group}`;
  return (
    <section className="sidebar-group">
      <h3>
        <button type="button" id={buttonId} aria-expanded={open} onClick={() => toggle(group)}>
          <Icon name={open ? "chevron-down" : "chevron-right"} />
          <Icon name={icon} />
          <span>{label}</span>
        </button>
      </h3>
      {open ? (
        <div role="region" aria-labelledby={buttonId} className="sidebar-group-body">
          {children}
        </div>
      ) : null}
    </section>
  );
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
