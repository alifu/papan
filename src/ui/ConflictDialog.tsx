import { Button } from "./Button";
import { Dialog } from "./Dialog";

export interface ConflictDialogProps {
  /** What changed, e.g. "This request". */
  readonly subject: string;
  readonly onKeepMine: () => void;
  readonly onLoadTheirs: () => void;
  /** Closes without choosing: the unsaved edits stay. */
  readonly onClose: () => void;
}

/** Asked when a save finds that the disk copy changed since it was loaded. */
export function ConflictDialog({ subject, onKeepMine, onLoadTheirs, onClose }: ConflictDialogProps) {
  return (
    <Dialog
      open
      title="Changed on disk"
      onClose={onClose}
      actions={
        <>
          <Button label="Keep mine" onClick={onKeepMine} />
          <Button label="Load theirs" onClick={onLoadTheirs} />
        </>
      }
    >
      <p>{subject} changed on disk while you were editing. Keep mine overwrites it. Load theirs drops your edits.</p>
    </Dialog>
  );
}
