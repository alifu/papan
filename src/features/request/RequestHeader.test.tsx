import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { makeTree } from "../../test/fixtures";
import { useCollectionsStore } from "../collections/collectionsStore";
import { copyAsCurl } from "../curl/copyAsCurl";
import { collectionLocation, scratchLocation } from "../locations";
import { RequestHeader } from "./RequestHeader";

vi.mock("../curl/copyAsCurl", () => ({ copyAsCurl: vi.fn() }));

describe("RequestHeader", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    useCollectionsStore.setState({ trees: [makeTree()] });
  });

  it("names the request, where it lives and its file", () => {
    render(<RequestHeader location={collectionLocation("c1", "auth/login.http.yaml")} title="login" dirty={false} canCopy onSave={() => {}} />);
    expect(screen.getByRole("heading", { name: "login" })).toBeVisible();
    expect(screen.getByText("My API / auth")).toBeVisible();
    expect(screen.getByText("auth/login.http.yaml")).toBeVisible();
  });

  it("says a scratch request is in Scratch and shows no file", () => {
    render(<RequestHeader location={scratchLocation("s1")} title="Quick" dirty={false} canCopy onSave={() => {}} />);
    expect(screen.getByText("Scratch")).toBeVisible();
    expect(screen.queryByText(/\.yaml/)).toBeNull();
  });

  it("saves only when there is something to save, and copies as cURL", async () => {
    const onSave = vi.fn();
    const { rerender } = render(<RequestHeader location={scratchLocation("s1")} title="Quick" dirty={false} canCopy onSave={onSave} />);
    expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
    rerender(<RequestHeader location={scratchLocation("s1")} title="Quick" dirty canCopy onSave={onSave} />);
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(onSave).toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Copy as cURL" }));
    expect(copyAsCurl).toHaveBeenCalled();
  });

  it("offers no cURL copy for protocols cURL cannot express", () => {
    render(<RequestHeader location={scratchLocation("s1")} title="Socket" dirty={false} canCopy={false} onSave={() => {}} />);
    expect(screen.queryByRole("button", { name: "Copy as cURL" })).toBeNull();
  });
});
