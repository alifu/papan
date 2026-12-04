import { describe, expect, it } from "vitest";
import type { MockSummary } from "../../ipc/bindings";
import { newResponse, newRule } from "./mockModel";
import { addressText, bucketItems, contentTypeOf, portInUse, ruleSummary, serverState, withContentType } from "./mockState";

const summary = (over: Partial<MockSummary> = {}): MockSummary => ({
  file: "a.mock.yaml", name: "A", port: 3000, routes: 0, running: false, url: null, error: null, ...over,
});
const IN_USE = "Port 3000 is already in use. Choose another port, or 0 for any free port.";

describe("mock state", () => {
  it("reads the port out of the backend's port message", () => {
    expect(portInUse(IN_USE)).toBe(3000);
    expect(portInUse("The certificate could not be made.")).toBeNull();
  });

  it("names the server state in words", () => {
    expect(serverState(summary(), false, undefined)).toEqual({ kind: "stopped", word: "stopped" });
    expect(serverState(summary(), true, undefined)).toEqual({ kind: "starting", word: "starting" });
    expect(serverState(summary(), false, IN_USE)).toEqual({ kind: "failed", word: "port in use" });
    expect(serverState(summary(), false, "Boom.")).toEqual({ kind: "failed", word: "failed" });
    expect(serverState(summary({ running: true }), false, IN_USE)).toEqual({ kind: "running", word: "running" });
    expect(serverState(summary({ error: "bad yaml" }), false, undefined)).toEqual({ kind: "unreadable", word: "cannot be read" });
  });

  it("shows where a server listens, or will", () => {
    expect(addressText(summary({ running: true, url: "http://127.0.0.1:4100" }))).toBe("127.0.0.1:4100");
    expect(addressText(summary())).toBe("localhost:3000");
    expect(addressText(summary({ port: 0 }))).toBe("any free port");
  });

  it("counts the items of a bucket that holds a list", () => {
    expect(bucketItems("[1,2,3]")).toBe(3);
    expect(bucketItems('{"a":1}')).toBeNull();
    expect(bucketItems("{{")).toBeNull();
  });

  it("describes the rules of a response", () => {
    const base = newResponse(false);
    expect(ruleSummary(base)).toBe("No rules");
    expect(ruleSummary(newResponse(true))).toBe("Used when no rules match");
    const rules = [
      { ...newRule(), target: "params" as const, modifier: "id", operator: "regex" as const, value: "^prd_" },
      { ...newRule(), target: "header" as const, modifier: "x", operator: "null" as const, invert: true },
    ];
    expect(ruleSummary({ ...base, rules })).toBe("params.id matches regex ^prd_ and not header.x is absent");
    expect(ruleSummary({ ...base, rules, rules_operator: "or" })).toContain(" or ");
  });

  it("reads and writes the Content-Type header without touching the others", () => {
    const other = { name: "x-a", value: "1", enabled: true };
    const added = withContentType([other], "text/plain");
    expect(added).toEqual([other, { name: "Content-Type", value: "text/plain", enabled: true }]);
    expect(contentTypeOf(added)).toBe("text/plain");
    expect(withContentType([{ name: "content-type", value: "a", enabled: true }], "b")).toEqual([{ name: "content-type", value: "b", enabled: true }]);
    expect(withContentType(added, "")).toEqual([other]);
    expect(contentTypeOf([other])).toBe("");
  });
});
