import { useEffect, useState } from "react";
import type { ScriptOwner, ScriptPhase, Scripts, UnapprovedScripts } from "../../ipc/bindings";
import { Button } from "../../ui/Button";
import { reportError } from "../../ui/toastStore";
import { approveScript, unapprovedScripts } from "../collections/api";

export interface ScriptApprovalProps {
  readonly owner: ScriptOwner;
  readonly phase: ScriptPhase;
  /** What the editor shows. */
  readonly scripts: Scripts;
  /** The copy on disk: only that can be approved. */
  readonly saved: Scripts;
}

/** Says that an AI assistant wrote the script shown, and lets the user approve it. */
export function ScriptApproval({ owner, phase, scripts, saved }: ScriptApprovalProps) {
  const [waiting, setWaiting] = useState<UnapprovedScripts | null>(null);
  const [checks, setChecks] = useState(0);
  const [busy, setBusy] = useState(false);
  const ownerKey = JSON.stringify(owner);

  useEffect(() => {
    let live = true;
    const check = async () => {
      try {
        const found = await unapprovedScripts(owner);
        if (live) setWaiting(found);
      } catch (err) {
        reportError(err);
      }
    };
    void check();
    return () => {
      live = false;
    };
    // `ownerKey` identifies `owner`, which is a new object on every render.
  }, [ownerKey, saved.pre_request, saved.post_response, checks]);

  const approve = async () => {
    setBusy(true);
    try {
      await approveScript(owner, phase, scripts[phase]);
    } catch (err) {
      reportError(err);
    }
    setBusy(false);
    setChecks((n) => n + 1);
  };

  if (!waiting?.pre_request && !waiting?.post_response) return null;
  if (!waiting[phase]) {
    return (
      <p role="note" className="scripts-approval">
        The other script waits for your approval.
      </p>
    );
  }
  const edited = scripts[phase] !== saved[phase];
  return (
    <div role="note" className="scripts-approval">
      <p>
        An AI assistant wrote or changed this script. It does not run until you approve it.
        {edited ? " Save your changes first." : ""}
      </p>
      <Button label="Approve script" disabled={edited || busy} onClick={() => void approve()} />
    </div>
  );
}
