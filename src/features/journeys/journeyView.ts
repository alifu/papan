import type { Check, CheckOp, VarSet } from "../../ipc/bindings";
import { relativeTime } from "../history/relativeTime";
import { NODE_LABELS, type Journey, type JourneyNode } from "./journeyModel";
import type { RunState } from "./runState";

const OP_TEXT: Readonly<Record<CheckOp, string>> = {
  eq: "==",
  ne: "!=",
  gt: ">",
  ge: ">=",
  lt: "<",
  le: "<=",
  contains: "contains",
  exists: "exists",
  not_exists: "does not exist",
};
const VALUELESS: readonly CheckOp[] = ["exists", "not_exists"];

export const nodeTitle = (node: JourneyNode): string => node.label || NODE_LABELS[node.type];

/** Every node but Start, in the order the edges reach them; unconnected ones come last. */
export function stepNodes(journey: Journey): JourneyNode[] {
  const nodes = journey.nodes ?? [];
  const reached: string[] = nodes.filter((n) => n.type === "start").map((n) => n.id);
  for (let i = 0; i < reached.length; i += 1) {
    for (const edge of journey.edges ?? []) {
      if (edge.from === reached[i] && !reached.includes(edge.to)) reached.push(edge.to);
    }
  }
  const ordered = [
    ...reached.flatMap((id) => nodes.filter((n) => n.id === id)),
    ...nodes.filter((n) => !reached.includes(n.id)),
  ];
  return ordered.filter((n) => n.type !== "start");
}

export const doneSteps = (journey: Journey, run: RunState): number =>
  stepNodes(journey).filter((n) => run.status[n.id] === "passed" || run.status[n.id] === "failed").length;

const describeCheck = (check: Check): string => {
  const source = check.source ?? "status";
  const op = check.op ?? "eq";
  const name = source === "status" ? "" : (check.name ?? "");
  const value = VALUELESS.includes(op) ? "" : (check.value ?? "");
  return [source, name, OP_TEXT[op], value].filter(Boolean).join(" ");
};

/** The status of the last response received up to the moment `nodeId` ran. */
function lastStatus(run: RunState, nodeId: string): number | null {
  const upTo = run.order.slice(0, run.order.indexOf(nodeId) + 1);
  for (const id of [...upTo].reverse()) {
    const response = run.results[id]?.response;
    if (response) return response.status;
  }
  return null;
}

export interface Assertion {
  readonly expected: string;
  /** What arrived instead; known only for status checks. */
  readonly received: string | null;
}

export function assertionOf(node: JourneyNode, run: RunState): Assertion | null {
  const checks = node.type === "assert" || node.type === "condition";
  if (!checks || !node.check || run.status[node.id] !== "failed") return null;
  const status = (node.check.source ?? "status") === "status" ? lastStatus(run, node.id) : null;
  return { expected: describeCheck(node.check), received: status === null ? null : `received ${status}` };
}

function failedCheckLine(node: JourneyNode, run: RunState): string | null {
  if (!assertionOf(node, run)?.received) return null;
  const op = node.check?.op ?? "eq";
  const wanted = op === "eq" ? node.check?.value : `${OP_TEXT[op]} ${node.check?.value ?? ""}`;
  return `${lastStatus(run, node.id)}, expected ${wanted}`;
}

/** What one step is doing or did, in a few words. */
export function stepLine(node: JourneyNode, run: RunState): string {
  if (node.type === "start") return "";
  const status = run.status[node.id];
  if (!status) return run.finished ? "skipped" : "";
  if (status === "running") return "running";
  const result = run.results[node.id];
  const ms = run.durations[node.id];
  const took = ms ? `${ms} ms` : "";
  if (result?.response) return [String(result.response.status), took].filter(Boolean).join(" · ");
  if (status === "failed") return failedCheckLine(node, run) ?? (result?.message || "failed");
  return took || "passed";
}

const plural = (count: number): string => (count === 1 ? "1 step" : `${count} steps`);

/** The sidebar's one line per journey; `nodes` counts the Start node too. */
export function runLine(nodes: number, run: RunState | undefined, nowMs: number): string {
  const steps = plural(Math.max(0, nodes - 1));
  if (run?.running) return `${steps} · running`;
  if (!run?.finished) return `${steps} · not run`;
  if (run.finished === "cancelled") return `${steps} · cancelled`;
  if (run.finished === "passed") return `${steps} · passed ${relativeTime(run.endedAt, nowMs)}`.trim();
  const failed = run.order.findIndex((id) => run.status[id] === "failed");
  return `${steps} · ${failed < 0 ? "failed" : `failed at step ${Math.max(1, failed)}`}`;
}

export function clockText(ms: number): string {
  const tenths = Math.floor(ms / 100);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(Math.floor(tenths / 600))}:${pad(Math.floor(tenths / 10) % 60)}.${tenths % 10}`;
}

/** Variables the run has set, latest value per name. The backend has already masked secrets. */
export function runVariables(run: RunState): VarSet[] {
  const latest = new Map(run.order.flatMap((id) => run.results[id]?.vars ?? []).map((v) => [v.name, v.value]));
  return [...latest].map(([name, value]) => ({ name, value }));
}
