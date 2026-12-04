import { Handle, Position, type NodeProps } from "@xyflow/react";
import { Icon } from "../../ui/icons";
import { LiveDot } from "../../ui/LiveDot";
import { MethodBadge } from "../../ui/MethodBadge";
import { nodeSummary, type StepNode } from "./flowMap";
import { nodeTitle } from "./journeyView";

/** One node of the canvas: number, title, what it does and what it did in the run. */
export function StepCard({ data, selected }: NodeProps<StepNode>) {
  const { node, status, runs, number, method, line } = data;
  const classes = ["journey-node", `journey-node-${node.type}`, selected ? "journey-node-selected" : "", status ? `journey-node-${status}` : ""]
    .filter(Boolean)
    .join(" ");
  const summary = nodeSummary(node);
  return (
    <div className={classes}>
      {node.type === "start" ? null : <Handle type="target" position={Position.Left} />}
      <div className="journey-node-head">
        {number === null ? null : <span className="journey-node-number">{number}</span>}
        {method ? <MethodBadge method={method} /> : null}
        <span className="journey-node-title">{nodeTitle(node)}</span>
        {runs > 1 ? <span className="journey-node-runs">×{runs}</span> : null}
        {status === "running" ? <LiveDot label="Running" /> : null}
        {status === "passed" || status === "failed" ? (
          <span className={`journey-mark journey-mark-${status}`} role="img" aria-label={status === "passed" ? "Passed" : "Failed"}>
            <Icon name={status === "passed" ? "check" : "close"} />
          </span>
        ) : null}
      </div>
      {line ? <div className={`journey-node-line journey-line-${status ?? "idle"}`}>{line}</div> : null}
      {summary ? <div className="journey-node-sub">{summary}</div> : null}
      {node.type === "end" ? null : <Handle type="source" position={Position.Right} />}
    </div>
  );
}
