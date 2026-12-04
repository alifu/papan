import { describe, expect, it } from "vitest";
import { addNode, connect, newJourney, patchNode } from "./journeyModel";
import { assertionOf, clockText, doneSteps, runLine, runVariables, stepLine, stepNodes } from "./journeyView";
import { EMPTY_RUN, type NodeResult, type RunState } from "./runState";

// Start(n1) -> Request(n2) -> Assert(n3), plus a loose Delay(n4)
const journey = () => {
  let j = addNode(newJourney("J"), "request", { x: 0, y: 0 });
  j = addNode(j, "assert", { x: 0, y: 0 });
  j = addNode(j, "delay", { x: 0, y: 0 });
  j = connect(connect(j, "n1", "n2"), "n2", "n3");
  return patchNode(j, "n3", { check: { source: "status", op: "eq", value: "201" } });
};
const result = (over: Partial<NodeResult> = {}): NodeResult => ({ message: "", response: null, vars: [], console: [], ...over });
const response = { status: 500, headers: [], body_preview: "", body_truncated: false };
const failed: RunState = {
  ...EMPTY_RUN,
  finished: "failed",
  startedAt: 0,
  endedAt: 1800,
  order: ["n1", "n2", "n3"],
  status: { n1: "passed", n2: "passed", n3: "failed" },
  durations: { n2: 98 },
  results: {
    n2: result({ response, vars: [{ name: "token", value: "a" }] }),
    n3: result({ message: "The check did not hold." }),
  },
};

describe("journeyView", () => {
  it("numbers the steps in flow order, leaving Start out and loose nodes last", () => {
    expect(stepNodes(journey()).map((n) => n.id)).toEqual(["n2", "n3", "n4"]);
  });

  it("says what each step did", () => {
    const [request, assert, delay] = stepNodes(journey());
    expect(stepLine(request!, failed)).toBe("500 · 98 ms");
    expect(stepLine(assert!, failed)).toBe("500, expected 201");
    expect(stepLine(delay!, failed)).toBe("skipped");
    expect(stepLine(delay!, EMPTY_RUN)).toBe("");
    expect(stepLine(delay!, { ...EMPTY_RUN, status: { n4: "running" } })).toBe("running");
    expect(doneSteps(journey(), failed)).toBe(2);
    expect(stepLine(journey().nodes![0]!, failed)).toBe("");
  });

  it("describes a failed check, with what arrived only for status checks", () => {
    const j = journey();
    expect(assertionOf(j.nodes![2]!, failed)).toEqual({ expected: "status == 201", received: "received 500" });
    const body = patchNode(j, "n3", { check: { source: "body", name: "id", op: "exists" } });
    expect(assertionOf(body.nodes![2]!, failed)).toEqual({ expected: "body id exists", received: null });
    expect(assertionOf(j.nodes![1]!, failed)).toBeNull();
  });

  it("sums a run up for the sidebar", () => {
    expect(runLine(4, undefined, 0)).toBe("3 steps · not run");
    expect(runLine(2, { ...EMPTY_RUN, running: true }, 0)).toBe("1 step · running");
    expect(runLine(4, failed, 0)).toBe("3 steps · failed at step 2");
    expect(runLine(4, { ...failed, finished: "passed" }, 121_800)).toBe("3 steps · passed 2m ago");
    expect(runLine(4, { ...failed, finished: "cancelled" }, 0)).toBe("3 steps · cancelled");
  });

  it("formats elapsed time and gathers variables, latest value winning", () => {
    expect(clockText(1800)).toBe("00:01.8");
    expect(clockText(65_040)).toBe("01:05.0");
    const again = { ...failed, order: ["n2", "n3"], results: { ...failed.results, n3: result({ vars: [{ name: "token", value: "b" }] }) } };
    expect(runVariables(again)).toEqual([{ name: "token", value: "b" }]);
  });
});
