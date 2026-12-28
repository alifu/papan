import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AppError } from "../../ipc/bindings";
import * as api from "../collections/api";
import { askingForHosts, hostsOf, useHostApprovalStore } from "./hostApproval";
import { HostApprovalDialog } from "./HostApprovalDialog";

vi.mock("../collections/api");

const refused: AppError = { code: "unapproved_host", message: "Not sent.", detail: "https://a.test\nwss://b.test" };

describe("HostApprovalDialog", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    useHostApprovalStore.setState({ hosts: [] });
  });

  it("approves exactly the hosts shown, then closes", async () => {
    vi.mocked(api.approveHosts).mockResolvedValue(null);
    render(<HostApprovalDialog />);
    expect(screen.queryByRole("dialog")).toBeNull();

    await expect(askingForHosts(Promise.reject(refused))).rejects.toBe(refused);
    expect(await screen.findByRole("dialog", { name: "Approve these hosts?" })).toHaveTextContent("https://a.test");
    expect(api.approveHosts).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Approve hosts" }));

    expect(api.approveHosts).toHaveBeenCalledWith(["https://a.test", "wss://b.test"]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("approves nothing on Cancel and stays open when approving fails", async () => {
    vi.mocked(api.approveHosts).mockRejectedValue({ code: "io", message: "No." });
    useHostApprovalStore.getState().ask(["https://a.test"]);
    render(<HostApprovalDialog />);

    await userEvent.click(screen.getByRole("button", { name: "Approve host" }));
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    vi.mocked(api.approveHosts).mockClear();
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(api.approveHosts).not.toHaveBeenCalled();
  });

  it("finds hosts in a result and ignores other errors", async () => {
    await askingForHosts(Promise.resolve({ error: refused }), (result) => hostsOf(result.error));
    expect(useHostApprovalStore.getState().hosts).toEqual(["https://a.test", "wss://b.test"]);
    expect(hostsOf({ code: "network", message: "x", detail: "https://a.test" })).toEqual([]);
  });
});
