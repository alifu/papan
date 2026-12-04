import { Button } from "../../ui/Button";
import { StatusPill } from "../../ui/StatusPill";
import type { StatusTone } from "../../ui/statusTone";
import type { MockView } from "./mockDraftStore";
import type { ServerKind, ServerState } from "./mockState";

const TONES: Readonly<Record<ServerKind, StatusTone>> = {
  running: "success",
  starting: "neutral",
  failed: "error",
  stopped: "neutral",
  unreadable: "error",
};

const capitalized = (word: string): string => word.charAt(0).toUpperCase() + word.slice(1);

export interface MockHeaderProps {
  readonly name: string;
  readonly state: ServerState;
  /** Where the running server listens, prefix included. */
  readonly url: string | null;
  readonly address: string;
  readonly latency: number;
  readonly view: MockView;
  readonly dirty: boolean;
  readonly onLatency: (ms: number) => void;
  readonly onView: (view: MockView) => void;
  readonly onCopy: () => void;
  readonly onSave: () => void;
  readonly onToggle: () => void;
}

export function MockHeader(props: MockHeaderProps) {
  const { state, url, view } = props;
  const starting = state.kind === "starting";
  const running = state.kind === "running";
  const viewButton = (id: MockView, label: string) => (
    <Button label={label} aria-pressed={view === id} onClick={() => props.onView(view === id ? "route" : id)} />
  );
  return (
    <header className="mock-header">
      <div className="mock-title">
        <div className="mock-name">
          <h1>{props.name}</h1>
          <StatusPill tone={TONES[state.kind]}>{capitalized(state.word)}</StatusPill>
        </div>
        <div className="mock-address">
          {url ? (
            <>
              <code className="mock-url">{url}</code>
              <Button icon="copy" aria-label="Copy URL" onClick={props.onCopy} />
            </>
          ) : (
            <code>{props.address}</code>
          )}
        </div>
      </div>
      <label className="mock-latency">
        <span>Latency</span>
        <input
          aria-label="Latency"
          inputMode="numeric"
          value={props.latency}
          onChange={(e) => props.onLatency(Math.max(0, Number(e.target.value) || 0))}
        />
        <span>ms</span>
      </label>
      {viewButton("settings", "Settings")}
      {viewButton("log", "Logs")}
      <Button label="Save" disabled={!props.dirty} onClick={props.onSave} />
      <Button
        variant="primary"
        icon={running ? "stop" : "play"}
        label={starting ? "Starting" : running ? "Stop server" : "Start server"}
        disabled={starting}
        onClick={props.onToggle}
      />
    </header>
  );
}
