import { render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { CaptureSummary, MockLogEntry } from "../ipc/bindings";
import { LiveLog } from "./mocks/LiveLog";
import { MockLog } from "./mocks/MockLog";
import { CaptureList } from "./webhooks/CaptureList";

const hit = (id: number, path: string, at: number) =>
  ({ id, at_ms: at, method: "GET", path, query: "", status: 200, duration_ms: 3, route_id: "r", headers: [], body_text: "", body_truncated: false }) as unknown as MockLogEntry;

afterEach(() => vi.useRealTimers());

describe("new rows", () => {
  it("marks live log hits that arrived while it was shown", () => {
    vi.useFakeTimers({ now: 10_000 });
    const old = hit(1, "/old", 9_000);
    const { rerender } = render(<LiveLog entries={[old]} running onOpen={() => {}} />);
    rerender(<LiveLog entries={[old, hit(2, "/new", 10_500)]} running onOpen={() => {}} />);
    expect(screen.getByRole("button", { name: /\/new/ })).toHaveClass("row-new");
    expect(screen.getByRole("button", { name: /\/old/ })).not.toHaveClass("row-new");
  });

  it("marks full log hits the same way", () => {
    vi.useFakeTimers({ now: 10_000 });
    const props = { onClear: () => {}, onCreateRoute: () => {} };
    const old = hit(1, "/old", 9_000);
    const { rerender } = render(<MockLog entries={[old]} {...props} />);
    rerender(<MockLog entries={[old, hit(2, "/new", 10_500)]} {...props} />);
    expect(screen.getByRole("button", { name: /\/new/ })).toHaveClass("row-new");
    expect(screen.getByRole("button", { name: /\/old/ })).not.toHaveClass("row-new");
  });

  it("marks unseen captures", () => {
    const capture = (id: string, path: string) => ({ id, at_ms: 1, method: "POST", path, size: 2, content_type: "" }) as CaptureSummary;
    render(<CaptureList captures={[capture("a", "/seen"), capture("b", "/unseen")]} selectedId={null} fresh={["b"]} unmatched={0} emptyText="" onSelect={() => {}} />);
    expect(screen.getByRole("button", { name: /\/unseen/ })).toHaveClass("row-new");
    expect(screen.getByRole("button", { name: /\/seen/ })).not.toHaveClass("row-new");
  });
});
