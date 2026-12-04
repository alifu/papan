import { describe, expect, it } from "vitest";
import { kindBadge } from "./requestKind";

describe("requestKind", () => {
  it.each([
    ["http", "GET", "GET"],
    ["graphql", "POST", "GQL"],
    ["soap", "POST", "SOAP"],
    ["ws", "GET", "WS"],
    ["grpc", "POST", "gRPC"],
    [null, "PUT", "PUT"],
  ] as const)("maps %s with %s to the badge %s", (kind, method, badge) => {
    expect(kindBadge(kind, method)).toBe(badge);
  });

  it("keeps a null method for folders", () => {
    expect(kindBadge(null, null)).toBeNull();
  });
});
