import { ListState } from "./ListState";
import type { LoadState } from "./loadState";

export interface PendingStateProps {
  readonly title: string;
  readonly load: Exclude<LoadState, "ready">;
  readonly what: string;
  readonly onRetry: () => void;
}

/** A main area that cannot yet say what exists. */
export function PendingState({ title, load, what, onRetry }: PendingStateProps) {
  return (
    <div className="empty-state">
      <h1>{title}</h1>
      <ListState load={load} count={0} what={what} empty={null} onRetry={onRetry} />
    </div>
  );
}
