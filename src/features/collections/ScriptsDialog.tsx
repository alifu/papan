import { lazy, useEffect, useState } from "react";
import type { ScriptTarget, Scripts } from "../../ipc/bindings";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { ListState } from "../../ui/ListState";
import { keyedState } from "../../ui/loadState";
import { reportError } from "../../ui/toastStore";
import type { ScriptPhase } from "../request/ScriptsEditor";
import { LazyScreen } from "../../ui/LazyScreen";
import { readScripts, writeScripts } from "./api";

// The editor brings CodeMirror with it, which the sidebar does not need until a dialog opens.
const ScriptsEditor = lazy(() => import("../request/ScriptsEditor").then((m) => ({ default: m.ScriptsEditor })));

export interface ScriptsDialogProps {
  readonly title: string;
  readonly target: ScriptTarget;
  readonly onClose: () => void;
}

/** Edits the scripts of a folder or collection. Mount it only while it is shown. */
export function ScriptsDialog({ title, target, onClose }: ScriptsDialogProps) {
  const [scripts, setScripts] = useState<Scripts | null>(null);
  const [phase, setPhase] = useState<ScriptPhase>("pre_request");
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let live = true;
    setFailed(false);
    readScripts(target).then(
      (loaded) => live && setScripts(loaded),
      (err: unknown) => {
        reportError(err);
        if (live) setFailed(true);
      },
    );
    return () => {
      live = false;
    };
    // The dialog is keyed to one target for its whole lifetime.
  }, [attempt]);

  const save = async () => {
    if (!scripts) return;
    setBusy(true);
    try {
      await writeScripts(target, scripts);
      onClose();
    } catch (err) {
      reportError(err);
      setBusy(false);
    }
  };

  return (
    <Dialog
      open
      title={title}
      onClose={onClose}
      actions={<Button label="Save" disabled={scripts === null || busy} onClick={() => void save()} />}
    >
      <ListState
        load={keyedState(scripts ?? undefined, failed)}
        count={scripts ? 1 : 0}
        what="scripts"
        empty={null}
        onRetry={() => setAttempt((n) => n + 1)}
      >
        {scripts ? (
          <LazyScreen fallback={<p className="empty-text" role="status">Loading the script editor…</p>}>
            <ScriptsEditor scripts={scripts} phase={phase} onPhase={setPhase} onChange={setScripts} />
          </LazyScreen>
        ) : null}
      </ListState>
    </Dialog>
  );
}
