import { getCurrentWindow, type Window } from "@tauri-apps/api/window";
import { Button } from "../ui/Button";
import { reportError } from "../ui/toastStore";

async function onWindow(run: (appWindow: Window) => Promise<void>): Promise<void> {
  try {
    await run(getCurrentWindow());
  } catch (err) {
    reportError(err);
  }
}

/** Minimize, maximize and close for the frameless window on Windows and Linux. */
export function WindowControls() {
  return (
    <div className="window-controls">
      <Button icon="window-minimize" aria-label="Minimize window" onClick={() => void onWindow((w) => w.minimize())} />
      <Button icon="window-maximize" aria-label="Maximize window" onClick={() => void onWindow((w) => w.toggleMaximize())} />
      <Button icon="close" aria-label="Close window" className="window-close" onClick={() => void onWindow((w) => w.close())} />
    </div>
  );
}
