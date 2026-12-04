import { PendingState } from "../../ui/PendingState";
import { useTabsStore } from "../../shell/tabsStore";
import { Button } from "../../ui/Button";
import { MAX_LISTENERS } from "./schema";
import { useWebhookStore } from "./webhookStore";

export async function createListener(): Promise<void> {
  const listener = await useWebhookStore.getState().create();
  if (listener) useTabsStore.getState().openWebhook(listener.config.id, listener.config.name);
}

/** The main area of the Webhooks module with no listener open. */
export function NoListener() {
  const count = useWebhookStore((s) => s.listeners.length);
  const load = useWebhookStore((s) => s.loadState);
  if (count === 0 && load !== "ready") {
    return <PendingState title="Webhooks" load={load} what="webhook listeners" onRetry={() => void useWebhookStore.getState().load()} />;
  }
  if (count > 0) {
    return (
      <div className="empty-state">
        <h1>No listener open</h1>
        <p>Select a listener in the sidebar.</p>
      </div>
    );
  }
  return (
    <div className="empty-state">
      <h1>No listeners yet</h1>
      <p>A listener receives webhooks on a local port and keeps the captures in memory.</p>
      <div className="empty-actions">
        <Button variant="primary" label="New listener" disabled={count >= MAX_LISTENERS} onClick={() => void createListener()} />
      </div>
    </div>
  );
}

export interface NothingSelectedProps {
  readonly listening: boolean;
  readonly onCopy: () => void;
}

/** The detail side while there is no capture to show. */
export function NothingSelected({ listening, onCopy }: NothingSelectedProps) {
  if (!listening) {
    return (
      <div className="empty-state">
        <h2>Start the listener to receive webhooks</h2>
      </div>
    );
  }
  return (
    <div className="empty-state">
      <h2>Waiting for the first request</h2>
      <p>Send a webhook to the URL above and it appears here.</p>
      <div className="empty-actions">
        <Button variant="primary" label="Copy URL" onClick={onCopy} />
      </div>
    </div>
  );
}
