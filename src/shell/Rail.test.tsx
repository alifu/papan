import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { installMemoryStorage } from "../ui/memoryStorage";
import { useDialogsStore } from "./dialogsStore";
import { selectSidebarOpen, useLayoutStore } from "./layoutStore";
import { Rail } from "./Rail";
import { useTabsStore } from "./tabsStore";

vi.mock("../features/scratch/api", () => ({ createScratch: vi.fn() }));

const button = (name: string) => screen.getByRole("button", { name });

describe("Rail", () => {
  beforeEach(() => {
    installMemoryStorage();
    useLayoutStore.setState(useLayoutStore.getInitialState(), true);
    useTabsStore.setState(useTabsStore.getInitialState(), true);
    useDialogsStore.setState({ open: null });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("slides one indicator to the active module", async () => {
    const { container } = render(<Rail />);
    const indicator = container.querySelector<HTMLElement>(".rail-indicator")!;
    expect(indicator.style.getPropertyValue("--rail-index")).toBe("0");
    await userEvent.click(button("Mocks"));
    expect(indicator.style.getPropertyValue("--rail-index")).toBe("1");
  });

  it("marks the active module and switches on click", async () => {
    render(<Rail />);
    expect(button("Requests")).toHaveAttribute("aria-current", "page");
    await userEvent.click(button("Mocks"));
    expect(useLayoutStore.getState().activeModule).toBe("mocks");
    expect(button("Mocks")).toHaveAttribute("aria-current", "page");
    expect(button("Requests")).not.toHaveAttribute("aria-current");
  });

  it("is one tab stop, moved through with the arrow keys", async () => {
    render(<Rail />);
    await userEvent.tab();
    expect(button("Requests")).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    expect(button("Mocks")).toHaveFocus();
    await userEvent.keyboard("{ArrowUp}{ArrowUp}");
    expect(button("Environments")).toHaveFocus();
    await userEvent.tab();
    expect(document.body).toHaveFocus();
  });

  it("collapses and expands the sidebar", async () => {
    render(<Rail />);
    await userEvent.click(button("Collapse sidebar"));
    expect(selectSidebarOpen(useLayoutStore.getState())).toBe(false);
    await userEvent.click(button("Expand sidebar"));
    expect(selectSidebarOpen(useLayoutStore.getState())).toBe(true);
  });

  it("opens the environments dialog", async () => {
    render(<Rail />);
    await userEvent.click(button("Environments"));
    expect(useDialogsStore.getState().open).toBe("environments");
  });
});
