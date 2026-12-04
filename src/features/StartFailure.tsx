import { Button } from "../ui/Button";
import { portInUse } from "./portInUse";
import "./startFailure.css";

export interface StartFailureProps {
  /** What failed to start, e.g. "server". */
  readonly subject: string;
  readonly message: string;
  readonly onChangePort: () => void;
  readonly onRetry?: () => void;
}

/** Why a local server or listener could not start, and what to do about it. */
export function StartFailure({ subject, message, onChangePort, onRetry }: StartFailureProps) {
  const port = portInUse(message);
  return (
    <div className="start-failure" role="alert">
      <div>
        <strong>{port === null ? `The ${subject} could not start` : `Port ${port} is already in use`}</strong>
        <p>{port === null ? message : "Another process is listening on it. Stop that process, or pick another port."}</p>
      </div>
      <div className="start-failure-actions">
        {onRetry ? <Button variant="primary" label="Retry" onClick={onRetry} /> : null}
        {port === null ? null : <Button label="Change port" onClick={onChangePort} />}
      </div>
    </div>
  );
}
