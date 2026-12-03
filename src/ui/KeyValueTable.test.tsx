import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { KeyValueTable, type KeyValueRow } from "./KeyValueTable";

function Harness() {
  const [rows, setRows] = useState<readonly KeyValueRow[]>([{ id: "a", name: "page", value: "1", enabled: true }]);
  return (
    <KeyValueTable
      label="Query parameters"
      rows={rows}
      onChange={setRows}
      inputAttrs={(text) => (text === "1" ? { title: "checked" } : {})}
    />
  );
}

describe("KeyValueTable", () => {
  it("is a labelled table with an empty trailing row that becomes a real one", async () => {
    render(<Harness />);
    expect(screen.getByRole("table", { name: "Query parameters" })).toBeInTheDocument();
    await userEvent.type(screen.getByRole("textbox", { name: "Name 2" }), "q");
    expect(screen.getByRole("textbox", { name: "Name 3" })).toHaveValue("");
  });

  it("applies the caller's attributes to a cell", () => {
    render(<Harness />);
    expect(screen.getByRole("textbox", { name: "Value 1" })).toHaveAttribute("title", "checked");
  });

  it("deletes a row with a named button", async () => {
    render(<Harness />);
    await userEvent.click(screen.getByRole("button", { name: "Delete row 1" }));
    expect(screen.queryByDisplayValue("page")).toBeNull();
  });
});

describe("KeyValueTable empty row", () => {
  it("says what goes in it", () => {
    render(<Harness />);
    expect(screen.getByRole("textbox", { name: "Name 2" })).toHaveAttribute("placeholder", "Name");
    expect(screen.getByRole("textbox", { name: "Value 2" })).toHaveAttribute("placeholder", "Value");
  });
});
