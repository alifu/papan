import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { LiveDot } from "./LiveDot";

describe("LiveDot", () => {
  it("is named when a label is given", () => {
    render(<LiveDot label="Running" />);
    expect(screen.getByRole("img", { name: "Running" })).toHaveClass("live-dot");
  });

  it("is hidden from assistive tech without a label", () => {
    const { container } = render(<LiveDot />);
    expect(container.firstElementChild).toHaveAttribute("aria-hidden", "true");
    expect(screen.queryByRole("img")).toBeNull();
  });

  it("marks a stopped service as off", () => {
    const { container } = render(<LiveDot live={false} />);
    expect(container.firstElementChild).toHaveClass("live-dot-off");
  });
});
