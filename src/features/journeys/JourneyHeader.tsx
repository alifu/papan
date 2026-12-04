import { Button } from "../../ui/Button";
import { Menu } from "../../ui/Menu";
import type { JourneyPanelView } from "./journeyDraftStore";
import { NODE_LABELS, PALETTE, type NodeType } from "./journeyModel";

export interface JourneyHeaderProps {
  readonly name: string;
  readonly file: string;
  readonly onFailure: "stop" | "continue";
  readonly dirty: boolean;
  readonly running: boolean;
  readonly done: number;
  readonly total: number;
  readonly view: JourneyPanelView;
  readonly onName: (name: string) => void;
  readonly onPolicy: (policy: "stop" | "continue") => void;
  readonly onTidy: () => void;
  readonly onSave: () => void;
  readonly onAdd: (type: NodeType) => void;
  readonly onView: (view: JourneyPanelView) => void;
  readonly onToggle: () => void;
}

export function JourneyHeader(props: JourneyHeaderProps) {
  const steps = props.total === 1 ? "1 step" : `${props.total} steps`;
  return (
    <header className="journey-head">
      <div className="journey-title">
        {/* The name is edited in place, so the heading is for screen readers only. */}
        <h1 className="visually-hidden">{props.name}</h1>
        <input aria-label="Journey name" className="journey-name" value={props.name} onChange={(e) => props.onName(e.target.value)} />
        <span className="journey-file">
          {`journeys/${props.file} · `}
          {props.running ? <span className="journey-progress-text">{`Running ${props.done}/${props.total}`}</span> : steps}
          {props.dirty ? <span className="journey-dirty">Unsaved changes</span> : null}
        </span>
      </div>
      <label className="journey-policy">
        On failure
        <select value={props.onFailure} onChange={(e) => props.onPolicy(e.target.value === "continue" ? "continue" : "stop")}>
          <option value="stop">Stop the run</option>
          <option value="continue">Continue</option>
        </select>
      </label>
      <Menu label="Add node" icon="plus" items={PALETTE.map((type) => ({ label: NODE_LABELS[type], onSelect: () => props.onAdd(type) }))} />
      <Button label="Tidy up" onClick={props.onTidy} />
      <Button label="Save" disabled={!props.dirty} onClick={props.onSave} />
      <div className="journey-views" role="group" aria-label="Side panel">
        <Button label="Edit" aria-pressed={props.view === "edit"} onClick={() => props.onView("edit")} />
        <Button label="Run log" aria-pressed={props.view === "run"} onClick={() => props.onView("run")} />
      </div>
      <Button variant="primary" icon={props.running ? "stop" : "play"} label={props.running ? "Stop" : "Run"} onClick={props.onToggle} />
    </header>
  );
}
