import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as api from "../collections/api";
import { ScriptApproval } from "./ScriptApproval";

vi.mock("../collections/api");

const owner = { type: "shared", target: { scope: "collection", collection_id: "c1" } } as const;
const saved = { enabled: true, pre_request: "theirs();", post_response: "more();" };
const show = (scripts = saved) =>
  render(<ScriptApproval owner={owner} phase="pre_request" scripts={scripts} saved={saved} />);

describe("ScriptApproval", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(api.unapprovedScripts).mockResolvedValue({ pre_request: true, post_response: false });
    vi.mocked(api.approveScript).mockResolvedValue(null);
  });

  it("approves exactly the text shown, then disappears", async () => {
    show();
    const button = await screen.findByRole("button", { name: "Approve script" });
    expect(screen.getByRole("note")).toHaveTextContent("does not run until you approve it");
    vi.mocked(api.unapprovedScripts).mockResolvedValue({ pre_request: false, post_response: false });

    await userEvent.click(button);

    expect(api.approveScript).toHaveBeenCalledWith(owner, "pre_request", "theirs();");
    expect(screen.queryByRole("note")).toBeNull();
  });

  it("asks to save an edited script first", async () => {
    show({ ...saved, pre_request: "theirs(); mine();" });
    expect(await screen.findByRole("button", { name: "Approve script" })).toBeDisabled();
    expect(screen.getByRole("note")).toHaveTextContent("Save your changes first");
  });

  it("names the other script when only that one waits", async () => {
    vi.mocked(api.unapprovedScripts).mockResolvedValue({ pre_request: false, post_response: true });
    show();
    expect(await screen.findByRole("note")).toHaveTextContent("The other script waits for your approval");
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("shows nothing when nothing waits", async () => {
    vi.mocked(api.unapprovedScripts).mockResolvedValue({ pre_request: false, post_response: false });
    show();
    await vi.waitFor(() => expect(api.unapprovedScripts).toHaveBeenCalled());
    expect(screen.queryByRole("note")).toBeNull();
  });
});
