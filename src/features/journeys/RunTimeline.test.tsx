import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { addNode, connect, newJourney, patchNode } from "./journeyModel";
import { RunTimeline } from "./RunTimeline";
import { EMPTY_RUN, type RunState } from "./runState";

let journey = addNode(newJourney("J"), "request", { x: 0, y: 0 }, { label: "Login" });
journey = addNode(journey, "assert", { x: 0, y: 0 }, { label: "Check" });
journey = patchNode(connect(connect(journey, "n1", "n2"), "n2", "n3"), "n3", { check: { source: "status", op: "eq", value: "201" } });
const run: RunState = {
  ...EMPTY_RUN,
  finished: "failed",
  steps: 3,
  startedAt: 0,
  endedAt: 1800,
  order: ["n1", "n2", "n3"],
  status: { n2: "passed", n3: "failed" },
  results: {
    n2: { message: "", response: { status: 500, headers: [], body_preview: "", body_truncated: false }, vars: [{ name: "token", value: "••••" }], console: [] },
    n3: { message: "The check did not hold.", response: null, vars: [], console: [] },
  },
};

describe("RunTimeline", () => {
  it("shows time, progress, steps, variables and the failed check", async () => {
    const onSelect = vi.fn();
    render(<RunTimeline journey={journey} run={run} node={journey.nodes![2]!} environment="Staging" onSelect={onSelect} />);
    expect(screen.getByRole("heading", { name: "Failed at step 2" })).toBeVisible();
    expect(screen.getByText("00:01.8")).toBeVisible();
    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "2");
    expect(screen.getByText("2 of 2 steps")).toBeVisible();
    expect(screen.getByText("Staging")).toBeVisible();
    expect(screen.getByRole("table", { name: "Run variables" })).toHaveTextContent("token");
    const check = screen.getByRole("group", { name: "Failed assertion" });
    expect(check).toHaveTextContent("status == 201");
    expect(check).toHaveTextContent("received 500");
    await userEvent.click(within(screen.getByRole("list", { name: "Steps" })).getByRole("button", { name: /Login/ }));
    expect(onSelect).toHaveBeenCalledWith("n2");
  });

  it("says nothing ran yet", () => {
    render(<RunTimeline journey={journey} run={EMPTY_RUN} node={null} environment={null} onSelect={vi.fn()} />);
    expect(screen.getByRole("heading", { name: "Not run yet" })).toBeVisible();
    expect(screen.queryByRole("progressbar")).toBeNull();
  });
});
