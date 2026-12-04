import { ListState } from "../../ui/ListState";
import { moveByArrows } from "../../ui/listKeys";
import type { WebhookListener } from "../../ipc/bindings";
import { useTabsStore } from "../../shell/tabsStore";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/icons";
import { LiveDot } from "../../ui/LiveDot";
import { Menu } from "../../ui/Menu";
import { listenerLine, listenerState } from "./listenerState";
import { MAX_LISTENERS } from "./schema";
import { createListener } from "./WebhookStates";
import { useWebhookStore } from "./webhookStore";
import "./webhooks.css";

const EMPTY_TEXT = "No webhook listeners yet.";

function ListenerCard({ listener, active }: { readonly listener: WebhookListener; readonly active: boolean }) {
  const { config, running, captured } = listener;
  const failure = useWebhookStore((s) => s.startErrors[config.id]);
  const state = listenerState(listener, failure);
  const line = state.kind === "failed" ? `${listenerLine(listener)} · ${state.word.toLowerCase()}` : listenerLine(listener);
  const store = useWebhookStore.getState();
  return (
    <li className={active ? "listener-card listener-card-active" : "listener-card"}>
      <span className="listener-dot">
        <LiveDot label={running ? "Running" : "Stopped"} live={running} beat={captured} />
      </span>
      <button
        type="button"
        className="listener-open"
        aria-label={`${config.name}, ${line}, ${captured === 1 ? "1 capture" : `${captured} captures`}`}
        aria-current={active}
        onClick={() => useTabsStore.getState().openWebhook(config.id, config.name)}
      >
        <span className="listener-top">
          <span className="listener-name">{config.name}</span>
          {captured > 0 ? <span className="listener-count">{captured}</span> : null}
        </span>
        <span className={`listener-line listener-line-${state.kind}`}>{line}</span>
      </button>
      <span className="listener-menu">
        <Menu
          label={`Actions for ${config.name}`}
          icon="chevron-down"
          items={[
            { label: running ? "Stop" : "Start", onSelect: () => void (running ? store.stop(config.id) : store.start(config.id)) },
            { label: "Delete", onSelect: () => void store.remove(config.id) },
          ]}
        />
      </span>
    </li>
  );
}

export function WebhooksPanel() {
  const listeners = useWebhookStore((s) => s.listeners);
  const loadState = useWebhookStore((s) => s.loadState);
  const openId = useTabsStore((s) => s.tabs.find((t) => t.id === s.activeTabId)?.webhookId);

  return (
    <div className="webhooks-panel">
      <div className="listener-actions">
        <Button icon="plus" aria-label="New listener" disabled={listeners.length >= MAX_LISTENERS} onClick={() => void createListener()} />
      </div>
      <ListState load={loadState} count={listeners.length} what="webhook listeners" empty={<p className="empty-text">{EMPTY_TEXT}</p>} onRetry={() => void useWebhookStore.getState().load()}>
        <ul onKeyDown={moveByArrows(".listener-open")} className="listener-list" aria-label="Webhook listeners">
          {listeners.map((listener) => (
            <ListenerCard key={listener.config.id} listener={listener} active={listener.config.id === openId} />
          ))}
        </ul>
      </ListState>
      <p className="listener-note">
        <Icon name="lock" />
        <span>Captures stay in memory only and are cleared when the app quits.</span>
      </p>
    </div>
  );
}
