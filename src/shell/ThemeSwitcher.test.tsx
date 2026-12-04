import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useApplyTheme } from "../theme/useApplyTheme";
import { installMatchMedia } from "../theme/matchMediaMock";
import { useThemeStore } from "../theme/themeStore";
import { installMemoryStorage } from "../ui/memoryStorage";
import { ThemeSwitcher } from "./ThemeSwitcher";

function Harness() {
  useApplyTheme();
  return <ThemeSwitcher />;
}

describe("ThemeSwitcher", () => {
  beforeEach(() => {
    installMemoryStorage();
    installMatchMedia(false);
    useThemeStore.setState(useThemeStore.getInitialState(), true);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  const openMenu = () => userEvent.click(screen.getByRole("menuitem", { name: "Theme" }));

  it("offers three modes with System checked", async () => {
    render(<Harness />);
    await openMenu();
    expect(screen.getAllByRole("menuitemradio")).toHaveLength(3);
    expect(screen.getByRole("menuitemradio", { name: "System" })).toBeChecked();
  });

  it("choosing Dark sets data-theme and checks it", async () => {
    render(<Harness />);
    await openMenu();
    await userEvent.click(screen.getByRole("menuitemradio", { name: "Dark" }));
    expect(document.documentElement.dataset.theme).toBe("dark");
    await openMenu();
    expect(screen.getByRole("menuitemradio", { name: "Dark" })).toBeChecked();
  });
});
