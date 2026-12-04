import { Button } from "../../ui/Button";
import { StatusPill } from "../../ui/StatusPill";
import type { StatusTone } from "../../ui/statusTone";
import { Toggle } from "../../ui/Toggle";
import type { ListenerKind, ListenerState } from "./listenerState";

const TONES: Readonly<Record<ListenerKind, StatusTone>> = { listening: "success", failed: "error", stopped: "neutral" };

export interface WebhookHeaderProps {
  readonly name: string;
  readonly state: ListenerState;
  readonly url: string | null;
  readonly line: string;
  readonly allInterfaces: boolean;
  readonly settingsOpen: boolean;
  readonly canClear: boolean;
  /** Whether starting is the main thing to do on this screen. */
  readonly leadWithStart: boolean;
  readonly onCopy: () => void;
  readonly onBind: (allInterfaces: boolean) => void;
  readonly onClear: () => void;
  readonly onSettings: () => void;
  readonly onToggle: () => void;
}

export function WebhookHeader(props: WebhookHeaderProps) {
  const listening = props.state.kind === "listening";
  return (
    <header className="webhook-header">
      <div className="webhook-title">
        <div className="webhook-name">
          <h1>{props.name}</h1>
          <StatusPill tone={TONES[props.state.kind]}>{props.state.word}</StatusPill>
        </div>
        <div className="webhook-address">
          {props.url ? (
            <>
              <code className="webhook-url">{props.url}</code>
              <Button icon="copy" aria-label="Copy listener URL" onClick={props.onCopy} />
            </>
          ) : (
            <code>{props.line}</code>
          )}
        </div>
      </div>
      {props.settingsOpen ? null : (
        <span className="webhook-bind">
          <span aria-hidden="true">All interfaces</span>
          <Toggle label="All interfaces" checked={props.allInterfaces} onChange={props.onBind} />
        </span>
      )}
      <Button label="Clear" aria-label="Clear captures" disabled={!props.canClear} onClick={props.onClear} />
      <Button label="Settings" aria-pressed={props.settingsOpen} onClick={props.onSettings} />
      <Button
        variant={props.leadWithStart ? "primary" : undefined}
        icon={listening ? "stop" : "play"}
        label={listening ? "Stop listener" : "Start listener"}
        onClick={props.onToggle}
      />
    </header>
  );
}
