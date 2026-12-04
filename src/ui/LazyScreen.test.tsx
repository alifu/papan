import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { lazy } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { LazyScreen } from "./LazyScreen";

const never = lazy(() => new Promise<never>(() => {}));

afterEach(() => vi.restoreAllMocks());

describe("LazyScreen", () => {
  it("says the screen is loading until its code arrives", () => {
    const Screen = never;
    render(<LazyScreen><Screen /></LazyScreen>);
    expect(screen.getByRole("heading", { level: 1, name: "Opening" })).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("Loading screen…");
  });

  it("takes a smaller placeholder for a part of a screen", () => {
    const Screen = never;
    render(<LazyScreen fallback={<p role="status">Loading part…</p>}><Screen /></LazyScreen>);
    expect(screen.getByRole("status")).toHaveTextContent("Loading part…");
    expect(screen.queryByRole("heading")).toBeNull();
  });

  it("shows the screen once loaded", async () => {
    const Screen = lazy(async () => ({ default: () => <p>Here</p> }));
    render(<LazyScreen><Screen /></LazyScreen>);
    expect(await screen.findByText("Here")).toBeInTheDocument();
  });

  it("explains a screen that cannot be loaded and offers to reload", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    // React also rethrows to the window in development; the boundary has handled it.
    const quiet = (event: ErrorEvent) => event.preventDefault();
    window.addEventListener("error", quiet);
    const reload = vi.fn();
    const Screen = lazy(() => Promise.reject(new Error("chunk gone")));
    render(<LazyScreen reload={reload}><Screen /></LazyScreen>);
    expect(await screen.findByRole("alert")).toHaveTextContent("This screen could not be opened");
    await userEvent.click(screen.getByRole("button", { name: "Reload Papan" }));
    expect(reload).toHaveBeenCalled();
    window.removeEventListener("error", quiet);
  });
});
