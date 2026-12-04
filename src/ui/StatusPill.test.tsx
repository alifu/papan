import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { StatusPill } from "./StatusPill";
import { statusTone } from "./statusTone";

describe("statusTone", () => {
  it.each([
    [200, "success"], [204, "success"], [301, "info"], [404, "error"], [503, "error"], [101, "neutral"], [0, "neutral"],
  ] as const)("maps %i to %s", (code, tone) => {
    expect(statusTone(code)).toBe(tone);
  });
});

describe("StatusPill", () => {
  it("shows its text in the tone's colour, with a decorative dot", () => {
    const { container } = render(<StatusPill tone="success">200 OK</StatusPill>);
    expect(screen.getByText("200 OK").closest(".status-pill")).toHaveClass("status-pill-success");
    expect(container.querySelector(".status-pill-dot")).toHaveAttribute("aria-hidden", "true");
  });
});
