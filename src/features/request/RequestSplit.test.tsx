import { act, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { RequestSplit } from "./RequestSplit";

type Callback = (entries: { contentRect: { width: number; height: number } }[]) => void;

function stubObserver() {
  let notify: Callback = () => {};
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(callback: Callback) {
        notify = callback;
      }
      observe() {}
      disconnect() {}
    },
  );
  return (width: number, height: number) => act(() => notify([{ contentRect: { width, height } }]));
}

const view = () => render(<RequestSplit request={<p>request</p>} response={<p>response</p>} />);
const splitter = () => screen.getByRole("separator", { name: "Resize response" });

describe("RequestSplit", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("puts the panes side by side in half each when there is room", () => {
    const resize = stubObserver();
    view();
    resize(1000, 600);
    expect(splitter()).toHaveAttribute("aria-orientation", "vertical");
    expect(splitter()).toHaveAttribute("aria-valuenow", "500");
  });

  it("stacks the panes below 720px, sharing the height", () => {
    const resize = stubObserver();
    view();
    resize(628, 400);
    expect(splitter()).toHaveAttribute("aria-orientation", "horizontal");
    expect(splitter()).toHaveAttribute("aria-valuenow", "168");
  });

  it("renders both panes before it can measure", () => {
    view();
    expect(screen.getByText("request")).toBeVisible();
    expect(screen.getByText("response")).toBeVisible();
  });
});
