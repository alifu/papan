import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useDialogsStore } from "../../shell/dialogsStore";
import { ResponseViewer } from "./ResponseViewer";

const refused = { code: "network", message: "Connection refused." } as const;

describe("response in flight", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("says it is sending at once and adds a skeleton only after 300ms", () => {
    const { container } = render(<ResponseViewer response={null} error={null} sending />);
    expect(screen.getByRole("status")).toHaveTextContent("Sending request…");
    expect(container.querySelector(".response-skeleton")).toBeNull();
    act(() => void vi.advanceTimersByTime(300));
    expect(container.querySelector(".response-skeleton")).toHaveAttribute("aria-hidden", "true");
  });
});

describe("failed request", () => {
  beforeEach(() => useDialogsStore.setState({ open: null }));

  it("names the failure and shows the engine's message", () => {
    render(<ResponseViewer response={null} error={refused} sending={false} />);
    expect(screen.getByText("Request failed")).toBeVisible();
    expect(screen.getByRole("alert")).toHaveTextContent("The request got no response");
    expect(screen.getByRole("alert")).toHaveTextContent("Connection refused.");
  });

  it("offers a retry and the environment editor", async () => {
    const onRetry = vi.fn();
    render(<ResponseViewer response={null} error={refused} sending={false} onRetry={onRetry} />);
    await userEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(onRetry).toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Edit environments" }));
    expect(useDialogsStore.getState().open).toBe("environments");
  });

  it("titles a timeout as a timeout", () => {
    render(<ResponseViewer response={null} error={{ code: "timeout", message: "Gave up after 30 s." }} sending={false} />);
    expect(screen.getByRole("alert")).toHaveTextContent("The request timed out");
  });
});
