import type { CSSProperties, KeyboardEvent } from "react";
import { Icon, type IconName } from "../ui/icons";
import { shortcutLabel } from "../ui/platform";
import { useDialogsStore } from "./dialogsStore";
import { MODULES, selectSidebarOpen, useLayoutStore } from "./layoutStore";
import { MODULE_META } from "./modules";
import { useTabsStore } from "./tabsStore";

interface RailButtonProps {
  readonly icon: IconName;
  readonly label: string;
  readonly hint?: string;
  readonly current?: boolean;
  /** True for the one button that Tab stops on; the arrow keys reach the rest. */
  readonly tabStop?: boolean;
  readonly onClick: () => void;
}

function RailButton({ icon, label, hint, current, tabStop, onClick }: RailButtonProps) {
  return (
    <button
      type="button"
      className="rail-button"
      aria-label={label}
      aria-current={current ? "page" : undefined}
      title={hint ? `${label} (${hint})` : label}
      tabIndex={tabStop ? 0 : -1}
      onClick={onClick}
    >
      <Icon name={icon} />
    </button>
  );
}

function moveFocus(event: KeyboardEvent<HTMLElement>): void {
  const offset = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
  if (offset === 0) return;
  event.preventDefault();
  const buttons = Array.from(event.currentTarget.querySelectorAll("button"));
  const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
  buttons[(index + offset + buttons.length) % buttons.length]?.focus();
}

export function Rail() {
  const activeModule = useLayoutStore((s) => s.activeModule);
  const sidebarOpen = useLayoutStore(selectSidebarOpen);
  const toggleSidebar = useLayoutStore((s) => s.toggleSidebar);
  const showModule = useTabsStore((s) => s.showModule);
  const showDialog = useDialogsStore((s) => s.show);

  return (
    <nav aria-label="Modules" className="rail" onKeyDown={moveFocus}>
      <span className="rail-indicator" aria-hidden="true" style={{ "--rail-index": MODULES.indexOf(activeModule) } as CSSProperties} />
      {MODULES.map((module, index) => (
        <RailButton
          key={module}
          icon={MODULE_META[module].icon}
          label={MODULE_META[module].label}
          hint={shortcutLabel(String(index + 1))}
          current={module === activeModule}
          tabStop={module === activeModule}
          onClick={() => showModule(module)}
        />
      ))}
      <div className="rail-spacer" />
      <RailButton
        icon="sidebar"
        label={sidebarOpen ? "Collapse sidebar" : "Expand sidebar"}
        hint={shortcutLabel("B")}
        onClick={toggleSidebar}
      />
      <RailButton icon="environment" label="Environments" onClick={() => showDialog("environments")} />
    </nav>
  );
}
