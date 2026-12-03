import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { installMatchMedia } from "../theme/matchMediaMock";
import { installMemoryStorage } from "../ui/memoryStorage";
import { TitleBar } from "./TitleBar";

const appWindow = vi.hoisted(() => ({
  minimize: vi.fn().mockResolvedValue(undefined),
  toggleMaximize: vi.fn().mockResolvedValue(undefined),
  close: vi.fn().mockResolvedValue(undefined),
}));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => appWindow }));
vi.mock("../features/environments/EnvSwitcher", () => ({ EnvSwitcher: () => <div>env</div> }));

describe("TitleBar", () => {
  beforeEach(() => {
    installMemoryStorage();
    installMatchMedia(false);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    vi.clearAllMocks();
  });

  it.each([
    ["Minimize window", "minimize"],
    ["Maximize window", "toggleMaximize"],
    ["Close window", "close"],
  ] as const)("draws %s outside macOS", async (name, method) => {
    vi.stubGlobal("navigator", { platform: "Win32" });
    render(<TitleBar />);
    await userEvent.setup().click(screen.getByRole("button", { name }));
    expect(appWindow[method]).toHaveBeenCalledOnce();
  });

  it("leaves the window controls to the system on macOS", () => {
    vi.stubGlobal("navigator", { platform: "MacIntel" });
    render(<TitleBar />);
    expect(screen.queryByRole("button", { name: "Close window" })).toBeNull();
    expect(screen.getByRole("menuitem", { name: "More" })).toBeVisible();
    expect(screen.getByRole("menuitem", { name: "Theme" })).toBeVisible();
  });

  it("is a drag region that does not include its controls", () => {
    render(<TitleBar />);
    expect(screen.getByRole("banner")).toHaveAttribute("data-tauri-drag-region");
    expect(screen.getByRole("toolbar", { name: "Main" }).closest("[data-tauri-drag-region] button")).toBeNull();
    expect(screen.getByRole("menuitem", { name: "More" })).not.toHaveAttribute("data-tauri-drag-region");
  });
});
