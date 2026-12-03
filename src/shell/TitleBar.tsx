import { EnvSwitcher } from "../features/environments/EnvSwitcher";
import { isMac } from "../ui/platform";
import { MenuBar } from "./MenuBar";
import { ThemeSwitcher } from "./ThemeSwitcher";
import { WindowControls } from "./WindowControls";

/**
 * Replaces the system title bar. Only elements carrying `data-tauri-drag-region` move the window,
 * so controls never do. macOS draws its own traffic lights over the left padding.
 */
export function TitleBar() {
  const mac = isMac();
  return (
    <header className={mac ? "titlebar titlebar-mac" : "titlebar"} data-tauri-drag-region="">
      <div className="brand">
        <svg className="brand-mark" viewBox="0 0 20 20" width="20" height="20" aria-hidden="true">
          <rect width="20" height="20" rx="5" fill="var(--accent-default)" />
          <path d="M4 5h12M6 10h8M4 15h12" stroke="var(--accent-on)" strokeWidth="2" />
        </svg>
        <span>Papan</span>
      </div>
      <div className="titlebar-spacer" data-tauri-drag-region="" />
      <div role="toolbar" aria-label="Main" className="titlebar-actions">
        <EnvSwitcher />
        <div role="menubar" aria-label="Application" className="titlebar-menus">
          <ThemeSwitcher />
          <MenuBar />
        </div>
        {mac ? null : <WindowControls />}
      </div>
    </header>
  );
}
