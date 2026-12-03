import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { MethodBadge } from "./MethodBadge";

describe("MethodBadge", () => {
  it.each([
    ["GET", "get"], ["POST", "post"], ["PUT", "put"], ["PATCH", "patch"], ["DELETE", "delete"],
    ["HEAD", "other"], ["GQL", "other"], ["gRPC", "other"],
  ])("gives %s the %s colour", (method, tone) => {
    const { container } = render(<MethodBadge method={method} />);
    expect(container.firstElementChild).toHaveClass("method-badge", `method-${tone}`);
  });

  it.each([["DELETE", "DEL"], ["OPTIONS", "OPT"]])("shortens %s to %s and keeps the full name as a title", (method, short) => {
    render(<MethodBadge method={method} />);
    expect(screen.getByText(short)).toHaveAttribute("title", method);
  });

  it("shows other methods as given, without a title", () => {
    render(<MethodBadge method="GET" />);
    expect(screen.getByText("GET")).not.toHaveAttribute("title");
  });
});
