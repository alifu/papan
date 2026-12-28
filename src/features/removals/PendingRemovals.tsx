import { useCallback, useEffect, useState } from "react";
import type { FileChange, PendingRemoval, RemovalChange, RemovalFailure, RemovalTarget } from "../../ipc/bindings";
import { useTabsStore } from "../../shell/tabsStore";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { reportError } from "../../ui/toastStore";
import { collectionLocation } from "../locations";
import * as api from "./api";
import "./removals.css";

const TYPE_NAMES: Record<RemovalTarget["type"], string> = {
  request: "Request",
  folder: "Folder",
  environment: "Environment",
  collection: "Whole collection",
};

const STATE_NOTES = {
  changed: "Changed since it was marked",
  gone: "Already gone",
  unreadable: "Papan cannot check this item",
} as const;

const CHANGE_NAMES: Record<FileChange, string> = { added: "Added", removed: "Removed", edited: "Edited" };

const choiceOf = (item: PendingRemoval) => ({ id: item.id, seen: item.seen });

const place = ({ target, collection_name }: PendingRemoval): string =>
  "path" in target ? `${collection_name} / ${target.path}` : collection_name;

const counted = (count: number, noun: string): string => `${count} ${noun}${count === 1 ? "" : "s"}`;

const changeLine = ({ file, change, details }: RemovalChange): string =>
  `${CHANGE_NAMES[change]} ${file}${details.length > 0 ? ` (${details.join(", ")})` : ""}`;

function closeTabs({ target, collection_id }: PendingRemoval): void {
  if (target.type === "environment") return;
  const path = target.type === "collection" ? "" : target.path;
  useTabsStore.getState().closeByLocation(collectionLocation(collection_id, path));
}

interface RowProps {
  readonly item: PendingRemoval;
  readonly checked: boolean;
  readonly failure: string | undefined;
  readonly onToggle: () => void;
  readonly onConfirmChange: () => void;
  readonly onKeep: () => void;
}

function Row({ item, checked, failure, onToggle, onConfirmChange, onKeep }: RowProps) {
  const name = item.name || TYPE_NAMES[item.target.type];
  const holdsOthers = item.target.type === "folder" || item.target.type === "collection";
  return (
    <li className="removal-row">
      <label className="removal-item">
        <input type="checkbox" checked={checked} disabled={item.state !== "ready"} onChange={onToggle} />
        <span>
          <strong>{name}</strong>
          <span className="removal-place">
            {TYPE_NAMES[item.target.type]} in {place(item)}
          </span>
          {item.disk_path ? <span className="removal-place">{item.disk_path}</span> : null}
          {holdsOthers ? (
            <span className="removal-place">
              Holds {counted(item.requests, "request")} and {counted(item.environments, "environment")}
            </span>
          ) : null}
          {item.keeps_other_files ? (
            <span className="removal-place">
              Only Papan files move; proto files and other files stay in the folder.
            </span>
          ) : null}
          {item.state === "ready" ? null : <span className="removal-state">{STATE_NOTES[item.state]}</span>}
          {failure ? (
            <span className="removal-state" role="alert">
              {failure}
            </span>
          ) : null}
        </span>
      </label>
      {item.changes.length > 0 ? (
        <ul className="removal-changes" aria-label={`Changes to ${name}`}>
          {item.changes.map((change) => (
            <li key={change.file}>{changeLine(change)}</li>
          ))}
        </ul>
      ) : null}
      {item.state === "changed" ? (
        <Button label="Confirm change" aria-label={`Confirm change to ${name}`} onClick={onConfirmChange} />
      ) : null}
      <Button label="Keep" aria-label={`Keep ${name}`} onClick={onKeep} />
    </li>
  );
}

/** What an AI assistant asked to remove. Nothing is selected until the user selects it. */
export function PendingRemovals() {
  const [items, setItems] = useState<readonly PendingRemoval[]>([]);
  const [open, setOpen] = useState(false);
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  const [failures, setFailures] = useState<readonly RemovalFailure[]>([]);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      setItems(await api.pendingRemovals());
    } catch (err) {
      reportError(err);
    }
  }, []);

  useEffect(() => {
    void load();
    const unlisten = api.subscribeRemovalsChanged(() => void load());
    unlisten.catch(reportError);
    return () => void unlisten.then((stop) => stop()).catch(() => {});
  }, [load]);

  const run = async (action: () => Promise<unknown>) => {
    setBusy(true);
    try {
      await action();
    } catch (err) {
      reportError(err);
    }
    await load();
    setBusy(false);
  };

  // An item that changed after it was selected drops out of the selection.
  const chosen = items.filter((item) => item.state === "ready" && selected.has(item.id));

  const moveToTrash = () =>
    run(async () => {
      const outcome = await api.removeMarked(chosen.map(choiceOf));
      outcome.removed.forEach(closeTabs);
      setFailures(outcome.failed);
      setSelected(new Set());
    });

  const toggle = (id: string) => {
    const next = new Set(selected);
    if (!next.delete(id)) next.add(id);
    setSelected(next);
  };

  const close = () => {
    setOpen(false);
    setSelected(new Set());
    setFailures([]);
  };

  if (items.length === 0 && !open) return null;

  return (
    <>
      {items.length > 0 ? (
        <Button
          className="removals-button"
          label={`Pending removals (${items.length})`}
          onClick={() => {
            setOpen(true);
            void load();
          }}
        />
      ) : null}
      <Dialog
        open={open}
        title="Pending removals"
        cancelLabel="Close"
        className="dialog-wide"
        onClose={close}
        actions={
          <Button
            variant="primary"
            label="Move to Trash"
            disabled={busy || chosen.length === 0}
            onClick={() => void moveToTrash()}
          />
        }
      >
        <p>
          {items.length === 0
            ? "Nothing is pending."
            : "An AI assistant asked to remove these. Only the items you select are moved to the system Trash."}
        </p>
        <ul className="removal-list">
          {items.map((item) => (
            <Row
              key={item.id}
              item={item}
              checked={chosen.includes(item)}
              failure={failures.find((failure) => failure.id === item.id)?.message}
              onToggle={() => toggle(item.id)}
              onConfirmChange={() => void run(() => api.reconfirmRemoval(choiceOf(item)))}
              onKeep={() => void run(() => api.dismissRemovals([item.id]))}
            />
          ))}
        </ul>
      </Dialog>
    </>
  );
}
