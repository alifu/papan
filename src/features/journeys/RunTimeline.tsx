import { Icon } from "../../ui/icons";
import { LiveDot } from "../../ui/LiveDot";
import { useNow } from "../../ui/useNow";
import type { Journey, JourneyNode } from "./journeyModel";
import { assertionOf, clockText, doneSteps, nodeTitle, runVariables, stepLine, stepNodes } from "./journeyView";
import { RunPanel } from "./RunPanel";
import type { NodeRunStatus, RunState } from "./runState";

const CLOCK_MS = 100;

function headingOf(run: RunState, steps: readonly JourneyNode[]): string {
  if (run.running) return "Running";
  if (!run.finished) return "Not run yet";
  if (run.finished === "passed") return "Passed";
  if (run.finished === "cancelled") return "Cancelled";
  const failed = steps.findIndex((n) => run.status[n.id] === "failed");
  return failed < 0 ? "Run failed" : `Failed at step ${failed + 1}`;
}

function StepMark({ status }: { readonly status: NodeRunStatus | undefined }) {
  if (status === "running") return <LiveDot />;
  if (status === "passed") return <Icon name="check" />;
  if (status === "failed") return <Icon name="close" />;
  return <span aria-hidden="true">·</span>;
}

export interface RunTimelineProps {
  readonly journey: Journey;
  readonly run: RunState;
  readonly node: JourneyNode | null;
  readonly environment: string | null;
  readonly onSelect: (nodeId: string) => void;
}

/** The run log: how far the run got, what each step did, and the selected step in detail. */
export function RunTimeline({ journey, run, node, environment, onSelect }: RunTimelineProps) {
  const now = useNow(CLOCK_MS, run.running);
  const steps = stepNodes(journey);
  const done = doneSteps(journey, run);
  const started = run.startedAt;
  const variables = runVariables(run);
  const assertion = node ? assertionOf(node, run) : null;
  return (
    <div className="journey-timeline">
      <div className="journey-timeline-head">
        <h2 className={run.finished === "failed" ? "journey-outcome-failed" : undefined}>{headingOf(run, steps)}</h2>
        {started === null ? null : <span className="journey-clock">{clockText(Math.max(0, (run.endedAt ?? now) - started))}</span>}
      </div>
      {started === null ? null : (
        <>
          <div className="journey-timeline-head journey-muted">
            <span>{`${done} of ${steps.length} steps`}</span>
            {environment ? <span>{environment}</span> : null}
          </div>
          <div className="journey-progress" role="progressbar" aria-label="Run progress" aria-valuemin={0} aria-valuemax={steps.length} aria-valuenow={done}>
            <span style={{ width: `${steps.length === 0 ? 0 : (done / steps.length) * 100}%` }} />
          </div>
          <ol className="journey-steps" aria-label="Steps">
            {steps.map((step) => (
              <li key={step.id}>
                <button type="button" aria-current={step.id === node?.id} onClick={() => onSelect(step.id)}>
                  <span className={`journey-mark journey-mark-${run.status[step.id] ?? "idle"}`}>
                    <StepMark status={run.status[step.id]} />
                  </span>
                  <span className="journey-step-title">{nodeTitle(step)}</span>
                  <span className={`journey-step-line journey-line-${run.status[step.id] ?? "idle"}`}>{stepLine(step, run)}</span>
                </button>
              </li>
            ))}
          </ol>
        </>
      )}
      {variables.length > 0 ? (
        <table className="journey-vars" aria-label="Run variables">
          <tbody>
            {variables.map((v) => (
              <tr key={v.name}>
                <th scope="row">{v.name}</th>
                <td>{v.value}</td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : null}
      {assertion ? (
        <div className="journey-assertion" role="group" aria-label="Failed assertion">
          <strong>Failed assertion</strong>
          <code>{assertion.expected}</code>
          {assertion.received ? <code className="journey-received">{assertion.received}</code> : null}
        </div>
      ) : null}
      <RunPanel run={run} node={node} />
    </div>
  );
}
