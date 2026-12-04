import { render, renderHook, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { motionAllowed } from "./motion";
import { LiveDot } from "./LiveDot";
import { Tabs } from "./Tabs";
import { TreeGroup } from "./TreeGroup";
import { useArrivedSinceMount } from "./useArrived";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("motionAllowed", () => {
  it("is false without matchMedia and follows the system preference with it", () => {
    vi.stubGlobal("matchMedia", undefined);
    expect(motionAllowed()).toBe(false);
    vi.stubGlobal("matchMedia", (query: string) => ({ matches: query.includes("no-preference") }));
    expect(motionAllowed()).toBe(true);
  });
});

describe("useArrivedSinceMount", () => {
  it("picks out what happened after the list appeared", () => {
    vi.useFakeTimers({ now: 10_000 });
    const { result } = renderHook(() => useArrivedSinceMount());
    expect(result.current(9_999)).toBe(false);
    expect(result.current(10_000)).toBe(true);
    expect(result.current(null)).toBe(false);
  });
});

describe("LiveDot", () => {
  it("starts its pulse again on a new beat", () => {
    const { container, rerender } = render(<LiveDot beat={1} />);
    const first = container.firstElementChild;
    rerender(<LiveDot beat={1} />);
    expect(container.firstElementChild).toBe(first);
    rerender(<LiveDot beat={2} />);
    expect(container.firstElementChild).not.toBe(first);
  });
});

describe("Tabs underline", () => {
  function Harness() {
    const [id, setId] = useState("a");
    return <Tabs label="Demo" selectedId={id} onSelect={setId} tabs={[{ id: "a", label: "One" }, { id: "b", label: "Two" }]} />;
  }

  it("moves one indicator under the selected tab", async () => {
    const place = (el: HTMLElement) => (el.textContent === "Two" ? { left: 52, width: 40 } : { left: 8, width: 36 });
    vi.spyOn(HTMLElement.prototype, "offsetLeft", "get").mockImplementation(function (this: HTMLElement) {
      return place(this).left;
    });
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function (this: HTMLElement) {
      return place(this).width;
    });
    const { container } = render(<Harness />);
    const indicator = () => container.querySelectorAll<HTMLElement>(".tabs-indicator");
    expect(indicator()).toHaveLength(1);
    expect(indicator()[0]!.style.transform).toBe("translateX(8px)");
    await userEvent.click(screen.getByRole("tab", { name: "Two" }));
    expect(indicator()[0]!.style.transform).toBe("translateX(52px)");
    expect(indicator()[0]!.style.width).toBe("40px");
  });
});

describe("TreeGroup chevron", () => {
  it("is one glyph that turns when the group opens", () => {
    const { container, rerender } = render(<TreeGroup label="Group" open={false} onToggle={() => {}}>x</TreeGroup>);
    const chevron = container.querySelector(".chevron")!;
    expect(chevron).not.toHaveClass("chevron-open");
    rerender(<TreeGroup label="Group" open onToggle={() => {}}>x</TreeGroup>);
    expect(container.querySelector(".chevron")).toBe(chevron);
    expect(chevron).toHaveClass("chevron-open");
  });
});
