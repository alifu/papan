import { lazy, useEffect, useRef, useState } from "react";
import type { ScriptTarget, Scripts } from "../../ipc/bindings";
import { isConflict } from "../../ipc/errors";
import { Button } from "../../ui/Button";
import { ConflictDialog } from "../../ui/ConflictDialog";
import { Dialog } from "../../ui/Dialog";
import { ListState } from "../../ui/ListState";
import { keyedState } from "../../ui/loadState";
import { reportError } from "../../ui/toastStore";
import type { ScriptPhase } from "../request/ScriptsEditor";
import { LazyScreen } from "../../ui/LazyScreen";
import { readScripts, subscribeCollectionChanged, writeScripts } from "./api";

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
  const [conflict, setConflict] = useState(false);
  /** The scripts the edits are based on, and what the editor holds now. */
  const loadedRef = useRef<Scripts | null>(null);
  const scriptsRef = useRef<Scripts | null>(null);
  scriptsRef.current = scripts;

  const adopt = (next: Scripts) => {
    loadedRef.current = next;
    setScripts(next);
  };

  useEffect(() => {
    let live = true;
    setFailed(false);
    readScripts(target).then(
      (loaded) => live && adopt(loaded),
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

  // Unedited scripts follow outside changes; edited ones are kept and checked on save.
  useEffect(() => {
    let live = true;
    let unlisten: (() => void) | undefined;
    const edited = () => scriptsRef.current !== loadedRef.current;
    void subscribeCollectionChanged((collectionId) => {
      if (collectionId !== target.collection_id || edited()) return;
      readScripts(target).then((next) => {
        if (live && !edited()) adopt(next);
      }, reportError);
    }).then((fn) => {
      if (live) unlisten = fn;
      else fn?.();
    });
    return () => {
      live = false;
      unlisten?.();
    };
  }, []);

  const save = async (overwrite: boolean) => {
    if (!scripts) return;
    setBusy(true);
    setConflict(false);
    try {
      await writeScripts(target, scripts, overwrite ? null : loadedRef.current);
      onClose();
    } catch (err) {
      if (isConflict(err)) setConflict(true);
      else reportError(err);
      setBusy(false);
    }
  };

  const loadTheirs = () => {
    setConflict(false);
    setAttempt((n) => n + 1);
  };

  return (
    <>
      <Dialog
        open
        title={title}
        onClose={onClose}
        actions={<Button label="Save" disabled={scripts === null || busy} onClick={() => void save(false)} />}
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
              <ScriptsEditor
                owner={{ type: "shared", target }}
                saved={loadedRef.current ?? scripts}
                scripts={scripts}
                phase={phase}
                onPhase={setPhase}
                onChange={setScripts}
              />
            </LazyScreen>
          ) : null}
        </ListState>
      </Dialog>
      {conflict ? (
        <ConflictDialog
          subject="These scripts"
          onKeepMine={() => void save(true)}
          onLoadTheirs={loadTheirs}
          onClose={() => setConflict(false)}
        />
      ) : null}
    </>
  );
}
