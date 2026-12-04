import { keyedState } from "../../ui/loadState";
import { useEffect, useState } from "react";
import { reportError, showToast } from "../../ui/toastStore";
import { copyText } from "../response/clipboard";
import { StartFailure } from "../StartFailure";
import { CaptureDetail } from "./CaptureDetail";
import { CaptureList } from "./CaptureList";
import { LAN_WARNING, ListenerEditor } from "./ListenerEditor";
import { listenerLine, listenerState } from "./listenerState";
import { WebhookHeader } from "./WebhookHeader";
import { NothingSelected } from "./WebhookStates";
import { useWebhookStore } from "./webhookStore";
import "./webhooks.css";
import { ConfirmDialog } from "../collections/ConfirmDialog";
import type { WebhookBind } from "../../ipc/bindings";

const NONE: readonly never[] = [];

function tunnelHint(url: string): string {
  const port = new URL(url).port;
  return `To expose it publicly, run cloudflared tunnel --url http://127.0.0.1:${port} or ngrok http ${port}`;
}

/** The capture shown: the one picked, or the first to turn up. It stays put when newer ones arrive. */
function useSelectedCapture(webhookId: string) {
  const captures = useWebhookStore((s) => s.captures[webhookId] ?? NONE);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const present = captures.some((c) => c.id === selectedId);
  const newest = captures[0]?.id ?? null;

  useEffect(() => {
    if (!present) setSelectedId(newest);
  }, [present, newest]);
  useEffect(() => {
    if (selectedId) useWebhookStore.getState().markSeen(webhookId, selectedId);
  }, [webhookId, selectedId]);

  return { captures, selectedId: present ? selectedId : null, select: setSelectedId };
}

export function WebhookTab({ webhookId }: { readonly webhookId: string }) {
  const listener = useWebhookStore((s) => s.listeners.find((l) => l.config.id === webhookId));
  const failure = useWebhookStore((s) => s.startErrors[webhookId]);
  const fresh = useWebhookStore((s) => s.fresh[webhookId] ?? NONE);
  const captureLoad = keyedState(useWebhookStore((s) => s.captures[webhookId]), useWebhookStore((s) => s.captureFailed[webhookId]));
  const { captures, selectedId, select } = useSelectedCapture(webhookId);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [focusPort, setFocusPort] = useState(false);
  const [askNetwork, setAskNetwork] = useState(false);

  useEffect(() => {
    void useWebhookStore.getState().loadCaptures(webhookId);
  }, [webhookId]);

  if (!listener) return <p className="empty-text">This listener no longer exists.</p>;
  const { config, url } = listener;
  const store = useWebhookStore.getState();
  const state = listenerState(listener, failure);
  const listening = state.kind === "listening";
  const allInterfaces = config.bind === "all_interfaces";

  const bind = (to: WebhookBind) => void store.save({ ...config, bind: to });

  const copyUrl = async () => {
    if (!url) return;
    try {
      await copyText(url);
      showToast({ kind: "info", message: "URL copied." });
    } catch (err) {
      reportError(err);
    }
  };

  return (
    <div className="webhook-tab">
      <WebhookHeader
        name={config.name}
        state={state}
        url={url}
        line={listenerLine(listener)}
        allInterfaces={allInterfaces}
        settingsOpen={settingsOpen}
        canClear={captures.length > 0 || listener.unmatched > 0}
        leadWithStart={state.kind === "stopped" && captures.length === 0}
        onCopy={() => void copyUrl()}
        onBind={(all) => (all ? setAskNetwork(true) : bind("loopback"))}
        onClear={() => void store.clearCaptures(webhookId)}
        onSettings={() => {
          setFocusPort(false);
          setSettingsOpen(!settingsOpen);
        }}
        onToggle={() => void (listening ? store.stop(webhookId) : store.start(webhookId))}
      />
      {askNetwork ? (
        <ConfirmDialog
          title="Open to your network?"
          message={LAN_WARNING}
          confirmLabel="Open to network"
          onConfirm={() => {
            setAskNetwork(false);
            bind("all_interfaces");
          }}
          onClose={() => setAskNetwork(false)}
        />
      ) : null}
      {url ? <p className="webhook-hint">{tunnelHint(url)}</p> : null}
      {allInterfaces && !settingsOpen ? (
        <p className="webhook-warning" role="note">
          {LAN_WARNING}
        </p>
      ) : null}
      {state.kind === "failed" && failure ? (
        <StartFailure
          subject="listener"
          message={failure}
          onRetry={() => void store.start(webhookId)}
          onChangePort={() => {
            setFocusPort(true);
            setSettingsOpen(true);
          }}
        />
      ) : null}
      {settingsOpen ? (
        <ListenerEditor key={JSON.stringify(config)} listener={listener} focusPort={focusPort} />
      ) : (
        <div className="webhook-columns">
          <CaptureList
            captures={captures}
            selectedId={selectedId}
            fresh={fresh}
            unmatched={listener.unmatched}
            emptyText={listening ? "Nothing captured yet" : "The listener is not running"}
            load={captureLoad}
            onRetry={() => void useWebhookStore.getState().loadCaptures(webhookId)}
            onSelect={select}
          />
          <div className="capture-side">
            {selectedId ? (
              <CaptureDetail key={selectedId} listener={listener} captureId={selectedId} />
            ) : state.kind === "failed" || captureLoad !== "ready" ? null : (
              <NothingSelected listening={listening} onCopy={() => void copyUrl()} />
            )}
          </div>
        </div>
      )}
    </div>
  );
}
