import type { ReactNode } from "react";
import { Button } from "./Button";
import type { LoadState } from "./loadState";

export interface ListStateProps {
  readonly load: LoadState;
  readonly count: number;
  /** Names the data, as in "Loading history…". */
  readonly what: string;
  /** Shown only when the read succeeded and found nothing. */
  readonly empty: ReactNode;
  readonly onRetry: () => void;
  readonly children?: ReactNode;
}

/** A list with its loading, failed and empty states. Rows already read stay on screen. */
export function ListState({ load, count, what, empty, onRetry, children }: ListStateProps) {
  const failure =
    load === "failed" ? (
      <div className="load-failed" role="alert">
        <span>{`Could not read ${what}.`}</span>
        <Button label="Retry" aria-label={`Retry reading ${what}`} onClick={onRetry} />
      </div>
    ) : null;
  if (count > 0) return <>{failure}{children}</>;
  if (failure) return failure;
  if (load === "loading") return <p className="empty-text" role="status">{`Loading ${what}…`}</p>;
  return <>{empty}</>;
}
