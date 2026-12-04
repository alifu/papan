import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { useThemeStore } from "../theme/themeStore";
import { ComponentGallery } from "./ComponentGallery";

vi.mock("../ui/code/CodeEditor", () => import("../ui/code/CodeEditor.mock"));

describe("ComponentGallery", () => {
  it("has a section for every primitive", () => {
    render(<ComponentGallery />);
    for (const name of ["Button", "Tabs", "Menu", "Dialog", "Splitter", "Toast", "MethodBadge", "StatusPill",
      "Toggle", "LiveDot", "KeyValueTable", "TreeGroup", "Code editor", "Icons"]) {
      expect(screen.getByRole("heading", { level: 2, name })).toBeInTheDocument();
    }
  });

  it("switches between the shipped themes", async () => {
    render(<ComponentGallery />);
    await userEvent.click(screen.getByRole("button", { name: "Dark" }));
    expect(useThemeStore.getState().mode).toBe("dark");
    expect(document.documentElement).toHaveAttribute("data-theme", "dark");
    await userEvent.click(screen.getByRole("button", { name: "Light" }));
    expect(document.documentElement).toHaveAttribute("data-theme", "light");
  });
});
