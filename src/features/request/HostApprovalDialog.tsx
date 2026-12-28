import { useState } from "react";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { reportError, showToast } from "../../ui/toastStore";
import { approveHosts } from "../collections/api";
import { useHostApprovalStore } from "./hostApproval";

/** Asks before a secret goes to an address that an AI assistant set or changed. */
export function HostApprovalDialog() {
  const hosts = useHostApprovalStore((s) => s.hosts);
  const close = useHostApprovalStore((s) => s.close);
  const [busy, setBusy] = useState(false);

  const approve = async () => {
    setBusy(true);
    try {
      await approveHosts([...hosts]);
      close();
      showToast({ kind: "info", message: "Approved. Send again." });
    } catch (err) {
      reportError(err);
    }
    setBusy(false);
  };

  const one = hosts.length === 1;
  return (
    <Dialog
      open={hosts.length > 0}
      title={one ? "Approve this host?" : "Approve these hosts?"}
      onClose={close}
      actions={<Button label={one ? "Approve host" : "Approve hosts"} disabled={busy} onClick={() => void approve()} />}
    >
      <p>An AI assistant set or changed where this is sent, and it can carry your secrets. Nothing was sent to:</p>
      <ul aria-label="Hosts to approve">
        {hosts.map((host) => (
          <li key={host}>
            <code>{host}</code>
          </li>
        ))}
      </ul>
      <p>Approve only an address you know.</p>
    </Dialog>
  );
}
