import { describe, expect, it } from "vitest";
import { makeTree } from "../../test/fixtures";
import { allRowKeys, filterRows } from "./filterRows";
import { visibleRows } from "./treeRows";

const trees = [makeTree()];
const rows = visibleRows(trees, allRowKeys(trees));
const names = (query: string) => filterRows(rows, query).map((r) => r.name);

describe("filterRows", () => {
  it("keeps a match with the rows above it, ignoring case", () => {
    expect(names("LOGIN")).toEqual(["My API", "auth", "login"]);
  });

  it("keeps everything under a matching folder", () => {
    expect(names("auth")).toEqual(["My API", "auth", "login", "logout"]);
  });

  it("returns nothing when no name matches", () => {
    expect(names("zzz")).toEqual([]);
  });

  it("returns every row for a blank query", () => {
    expect(names("  ")).toHaveLength(rows.length);
  });

  it("leaves each row's position among its siblings alone", () => {
    const logout = filterRows(rows, "logout").find((r) => r.name === "logout");
    expect(logout?.index).toBe(1);
  });
});
