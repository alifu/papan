import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { Toggle } from "./Toggle";

function Harness() {
  const [on, setOn] = useState(false);
  return <Toggle label="Enabled" checked={on} onChange={setOn} />;
}

describe("Toggle", () => {
  it("is a named switch that reports its state", () => {
    render(<Harness />);
    expect(screen.getByRole("switch", { name: "Enabled" })).toHaveAttribute("aria-checked", "false");
  });

  it("flips on click, Space and Enter", async () => {
    render(<Harness />);
    const toggle = screen.getByRole("switch");
    await userEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-checked", "true");
    await userEvent.keyboard(" ");
    expect(toggle).toHaveAttribute("aria-checked", "false");
    await userEvent.keyboard("{Enter}");
    expect(toggle).toHaveAttribute("aria-checked", "true");
  });

  it("does nothing when disabled", async () => {
    const onChange = vi.fn();
    render(<Toggle label="Enabled" checked={false} onChange={onChange} disabled />);
    await userEvent.click(screen.getByRole("switch"));
    expect(onChange).not.toHaveBeenCalled();
  });
});
