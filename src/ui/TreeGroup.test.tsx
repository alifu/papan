import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { TreeGroup } from "./TreeGroup";

function Harness({ count }: { readonly count?: number }) {
  const [open, setOpen] = useState(true);
  return (
    <TreeGroup label="Scratch" icon="note" count={count} open={open} onToggle={() => setOpen(!open)}>
      <p>child</p>
    </TreeGroup>
  );
}

describe("TreeGroup", () => {
  it("is a heading button that expands and collapses its region", async () => {
    render(<Harness />);
    const header = screen.getByRole("button", { name: "Scratch" });
    expect(header).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("region", { name: "Scratch" })).toHaveTextContent("child");
    await userEvent.click(header);
    expect(header).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByText("child")).toBeNull();
  });

  it("shows a count when given", () => {
    render(<Harness count={3} />);
    expect(screen.getByRole("button", { name: /Scratch/ })).toHaveTextContent("3");
  });
});
