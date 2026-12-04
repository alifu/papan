import { describe, expect, it } from "vitest";
import { collectionLocation, scratchLocation } from "../features/locations";
import { emptyContent } from "../features/request/content";
import { makeTree } from "../test/fixtures";
import { tabBadge } from "./tabBadge";

const trees = [makeTree()];

describe("tabBadge", () => {
  it("prefers the loaded content, drafts included", () => {
    const content = { ...emptyContent(), method: "PATCH" };
    expect(tabBadge(collectionLocation("c1", "health.http.yaml"), content, [], trees)).toBe("PATCH");
  });

  it("reads a not yet loaded request from its collection", () => {
    expect(tabBadge(collectionLocation("c1", "health.http.yaml"), null, [], trees)).toBe("GET");
  });

  it("reads a not yet loaded scratch request from the scratch list", () => {
    const item = { id: "s1", name: "n", kind: "graphql" as const, method: "POST" };
    expect(tabBadge(scratchLocation("s1"), null, [item], trees)).toBe("GQL");
  });

  it("is empty for a request it cannot find", () => {
    expect(tabBadge(scratchLocation("gone"), null, [], trees)).toBeNull();
  });
});
