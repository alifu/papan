import { copyAsCurl } from "../features/curl/copyAsCurl";
import { Menu } from "../ui/Menu";
import { shortcutLabel } from "../ui/platform";
import { saveActiveRequest, sendActiveRequest } from "./activeRequest";
import { useDialogsStore } from "./dialogsStore";
import { useLayoutStore } from "./layoutStore";
import { useTabsStore } from "./tabsStore";

/** The title bar's "more" menu: every app action that has no button of its own. */
export function MenuBar() {
  const newTab = useTabsStore((s) => s.newTab);
  const closeTab = useTabsStore((s) => s.closeTab);
  const showDialog = useDialogsStore((s) => s.show);
  const toggleSidebar = useLayoutStore((s) => s.toggleSidebar);

  const closeActiveTab = () => {
    const { activeTabId } = useTabsStore.getState();
    if (activeTabId) closeTab(activeTabId);
  };

  return (
    <Menu
      label="More"
      icon="more"
      className="menu-end"
      items={[
        { label: "New Tab", shortcut: shortcutLabel("N"), onSelect: newTab },
        { label: "Save", shortcut: shortcutLabel("S"), onSelect: saveActiveRequest },
        { label: "Close Tab", shortcut: shortcutLabel("W"), onSelect: closeActiveTab },
        { label: "Send", shortcut: shortcutLabel("Enter"), onSelect: sendActiveRequest, separatorBefore: true },
        { label: "Copy as cURL", shortcut: shortcutLabel("Shift+C"), onSelect: () => void copyAsCurl() },
        { label: "Manage cookies…", onSelect: () => showDialog("cookies") },
        { label: "Import cURL…", onSelect: () => showDialog("import-curl"), separatorBefore: true },
        { label: "Import Postman…", onSelect: () => showDialog("import-postman") },
        { label: "Export to Postman…", onSelect: () => showDialog("export-postman") },
        { label: "Clone Repository…", onSelect: () => showDialog("clone-git") },
        { label: "Toggle Sidebar", shortcut: shortcutLabel("B"), onSelect: toggleSidebar, separatorBefore: true },
        { label: "Network settings…", onSelect: () => showDialog("network") },
      ]}
    />
  );
}
