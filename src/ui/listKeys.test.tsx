import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { moveByArrows } from "./listKeys";

const List = () => (
  <ul onKeyDown={moveByArrows(".row")}>
    {["one", "two", "three"].map((name) => (
      <li key={name}>
        <button type="button" className="row">{name}</button>
        <button type="button">{`menu ${name}`}</button>
      </li>
    ))}
  </ul>
);

const row = (name: string) => screen.getByRole("button", { name });

describe("moveByArrows", () => {
  it("moves between rows with the arrows, Home and End, stopping at the ends", async () => {
    render(<List />);
    row("one").focus();
    await userEvent.keyboard("{ArrowDown}");
    expect(row("two")).toHaveFocus();
    await userEvent.keyboard("{End}{ArrowDown}");
    expect(row("three")).toHaveFocus();
    await userEvent.keyboard("{Home}{ArrowUp}");
    expect(row("one")).toHaveFocus();
  });

  it("leaves other controls in the list alone", async () => {
    render(<List />);
    row("menu one").focus();
    await userEvent.keyboard("{ArrowDown}");
    expect(row("menu one")).toHaveFocus();
  });
});
