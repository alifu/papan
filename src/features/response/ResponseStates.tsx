import { useEffect, useState } from "react";
import type { AppError } from "../../ipc/bindings";
import { toUserMessage } from "../../ipc/errors";
import { useDialogsStore } from "../../shell/dialogsStore";
import { Button } from "../../ui/Button";
import { LiveDot } from "../../ui/LiveDot";
import { StatusPill } from "../../ui/StatusPill";
import { useNow } from "../../ui/useNow";

/** A skeleton that flashes for a quick answer reads as noise, so it waits. */
export const SKELETON_AFTER_MS = 300;
const SKELETON_BARS = [140, 220, 180, 260, 120, 200];

/** `network`, `timeout` and `cancelled` carry user-ready messages from the engine. */
export const errorText = (error: AppError): string =>
  error.code === "cancelled" ? "Cancelled" : error.message.trim() || toUserMessage(error);

export function ResponseEmpty() {
  return (
    <div className="response-center">
      <h2>No response yet</h2>
      <p>Send a request to see the response.</p>
    </div>
  );
}

const ELAPSED_TICK_MS = 100;

function Elapsed({ since }: { readonly since: number }) {
  const now = useNow(ELAPSED_TICK_MS);
  return <span className="response-elapsed">{`${(Math.max(0, now - since) / 1000).toFixed(1)} s`}</span>;
}

export function ResponseSending({ since }: { readonly since?: number | null }) {
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setSlow(true), SKELETON_AFTER_MS);
    return () => clearTimeout(timer);
  }, []);
  return (
    <>
      <div className="response-status">
        <span className="response-sending" role="status">
          <LiveDot />
          Sending request…
        </span>
        {since ? <Elapsed since={since} /> : null}
      </div>
      {slow ? (
        <div className="response-skeleton" aria-hidden="true">
          {SKELETON_BARS.map((width) => (
            <span key={width} style={{ width }} />
          ))}
        </div>
      ) : null}
    </>
  );
}

const HEADINGS: Partial<Record<AppError["code"], string>> = {
  network: "The request got no response",
  timeout: "The request timed out",
};
const NETWORK_HINT = "Check the URL, that the server is running, and the variables in the active environment.";

export function ResponseError({ error, onRetry }: { readonly error: AppError; readonly onRetry?: () => void }) {
  const cancelled = error.code === "cancelled";
  const reachedNetwork = error.code === "network" || error.code === "timeout";
  return (
    <>
      <div className="response-status">
        <StatusPill tone={cancelled ? "neutral" : "error"}>{cancelled ? "Not finished" : "Request failed"}</StatusPill>
      </div>
      <div className="response-center">
        <div role="alert" className="response-failure">
          <h2>{cancelled ? "Cancelled" : (HEADINGS[error.code] ?? "The request could not be sent")}</h2>
          {cancelled ? null : <p className="response-reason">{errorText(error)}</p>}
          {reachedNetwork ? <p>{NETWORK_HINT}</p> : null}
        </div>
        <div className="response-actions">
          {onRetry ? <Button label="Retry" onClick={onRetry} /> : null}
          {reachedNetwork ? (
            <Button label="Edit environments" onClick={() => useDialogsStore.getState().show("environments")} />
          ) : null}
        </div>
      </div>
    </>
  );
}
