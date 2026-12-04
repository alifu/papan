import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const source = readFileSync("src/ui/code/theme.ts", "utf8");

describe("code editor theme", () => {
  it.each(["--code-key", "--code-string", "--code-number", "--code-punct"])("colours code with %s", (token) => {
    expect(source).toContain(`var(${token})`);
  });

  it("uses no legacy token names", () => {
    expect(source).not.toMatch(/var\(--(syntax|color)-/);
  });
});
